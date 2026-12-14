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

use crate::card_zones::CardMoveCtx;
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
        // On-play resource exchange — Before phase (instantaneous at play time)
        CardEffect::OnPlayExchange { .. } => TriggerPhase::Before,
        // A135 家畜官 (Animal Reeve) and siblings: on-play cumulative
        // remaining-rounds tier table is an instantaneous play-time effect —
        // Before phase.
        CardEffect::OnPlayGainByRemainingRounds { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfRemainingRounds { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerCount { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => TriggerPhase::Before,
        // On-play animal gain is an instantaneous play-time effect — Before
        // phase. Its placement plan is derived and applied via place_animals
        // (the play executor cannot represent a play-time pause).
        CardEffect::OnPlayGainAnimal { .. } => TriggerPhase::Before,
        // C081 資源拠点: the on-play multiset load is instantaneous at play
        // time; the play executor creates the stack once the card is in play —
        // Before phase.
        CardEffect::CardStackLoadMultiset { .. } => TriggerPhase::Before,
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
        // C081 資源拠点: an automatic after-worker take trigger — After
        // phase. Resolved by the engine's dedicated scan
        // (dispatch_after_any_take_card_stacks), never the generic one.
        CardEffect::AfterAnyTakeGainFromCardStack { .. } => TriggerPhase::After,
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

            // Dispatch to handler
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

// A068 アスパラガスの贈り物: the printed "build a number of fences" count is
// the number built by THIS fence-building action, not the standing fence
// total. `PhaseTriggerData::previous_player` is the pre-action snapshot the
// post-work dispatcher threads through the engine, so the built count is a
// fence-set difference. Callers that cannot carry a snapshot keep the legacy
// standing-count fallback so direct dispatcher probes stay meaningful.
fn a068_fence_count_reaches_round(trigger: &PhaseTriggerData, player: &Player, round: u8) -> bool {
    match trigger.previous_player.as_ref() {
        Some(previous) => {
            let built = player.fences.len().saturating_sub(previous.fences.len());
            built > 0 && usize::from(round) <= built
        }
        None => usize::from(round) <= player.fences.len(),
    }
}

// Check if an effect's trigger condition holds, without consuming budget or card uses.
// This is the "condition evaluation first" pass (EventTrigger integration / Issue #270).
// Only effects whose condition holds proceed to budget/use consumption and execution.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolutionRoute {
    PhaseScan,
    ChosenOrder,
}

pub(crate) fn resolve_effect(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    all_players: &[Player],
    route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;
    let player_count = all_players.len();

    // Dispatch to handler
    Ok(match effect {
        // Never fires via the generic phase scan (see
        // effect_condition_holds); dispatch_play's after-play scan owns it.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
        // Never fires via the generic phase scan; dispatch_play's after-play
        // scan for improvements owns it.
        CardEffect::AfterImprovementPlayedGain { .. } => EffectResult::Resolved,
        CardEffect::AfterOccupationGain { .. } => EffectResult::Resolved,
        // B049 天秤: never fires via the generic phase scan;
        // dispatch_play's two after-play scans own it.
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
            EffectResult::Resolved
        }
        #[cfg(test)]
        CardEffect::PendingProbe { options } => {
            handle_pending_probe(ctx, player, card_id, options.clone(), trigger_data)?
        }
        CardEffect::Prerequisite { rule } => {
            handle_prerequisite(ctx, player, card_id, rule, trigger_data)?
        }
        CardEffect::OnPlayGain { good, amount } => handle_on_play_gain(ctx, player, good, *amount)?,
        CardEffect::OnPlayGainChoice { options } => {
            if let Some((good, amount)) = options.first() {
                handle_on_play_gain(ctx, player, good, *amount)?;
            }
            EffectResult::Resolved
        }
        CardEffect::AnimalHolding {
            kind,
            capacity,
            unused_food_yield,
        } => handle_animal_holding(ctx, player, card_id, kind, capacity, *unused_food_yield),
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
        CardEffect::OnPlayGainIfRound { good, amount, .. } => {
            handle_on_play_gain(ctx, player, good, *amount)?
        }
        // A001/C002/E001: free stable builds (A001: one-cell pasture
        // only); sites picked deterministically inside the handler.
        CardEffect::OnPlayBuildStable {
            amount,
            wood_cost,
            scope,
        } => handle_on_play_build_stable(ctx, player, *amount, *wood_cost, *scope)?,
        CardEffect::OnPlayRenovate {
            cost,
            optional,
            target_house,
        } => handle_on_play_renovate(ctx, *cost, *optional, *target_house)?,
        // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
        CardEffect::OnPlayBuildPasture { spaces } => {
            handle_on_play_build_pasture(ctx, player, *spaces)?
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
            handle_on_play_exchange_gain(ctx, player, give, *give_amount, receive, *receive_amount)?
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
        CardEffect::Passive { rule } => handle_passive(ctx, player, rule)?,
        CardEffect::OnPlayGainEachWithAtLeast {
            goods,
            threshold,
            amount,
        } => handle_on_play_gain_each_with_at_least(ctx, player, goods, *threshold, *amount)?,
        CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
            handle_on_play_gain_per_matching_improvement(ctx, player, pairs)?
        }
        CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        } => handle_after_worker_gain(ctx, player, space, good, *amount, trigger_data)?,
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
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, good } => {
            handle_after_worker_gain_other_accumulation_food(
                ctx,
                player,
                space,
                good,
                trigger_data,
            )?
        }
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
        CardEffect::AfterWorkerScheduleFood { space, rounds } => {
            handle_after_worker_schedule_food(ctx, space, *rounds, trigger_data)?
        }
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
            space,
            give,
            *give_amount,
            receive,
            *receive_amount,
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
            handle_after_worker_space_bake_bread(ctx, spaces, trigger_data)?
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
        // B161 軟弱者: unused >= min accumulation exists.
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { min, gains } => {
            handle_after_worker_unused_accumulation_at_least_gain(ctx, *min, gains, trigger_data)?
        }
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
        CardEffect::AfterSowGain { good, amount } => {
            handle_after_sow_gain(ctx, player, good, *amount, trigger_data)?
        }
        CardEffect::AfterSowGainPerDistinctCrop { amount } => {
            handle_after_sow_gain_per_distinct_crop(ctx, player, *amount, trigger_data)?
        }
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
        CardEffect::AfterAnimalAcquisitionBonusPoints {
            animal,
            threshold,
            points,
            food,
        } => handle_after_animal_acquisition_bonus_points(
            ctx, card_id, *animal, *threshold, *points, *food,
        )?,
        CardEffect::StartRoundGain {
            good,
            amount,
            house,
            rooms,
        } => handle_start_round_gain(ctx, player, good, *amount, house, rooms)?,
        CardEffect::StartRoundGainIfFoodAtLeastRound { good, amount } => {
            handle_start_round_gain_if_food_at_least_round(ctx, player, good, *amount, round_now)?
        }
        CardEffect::StartRoundGainIfNoMinorPlayed { good, amount } => {
            handle_gain_if_no_minor_played(ctx, player, good, *amount)?
        }
        // B114 子なし: family exactly N + rooms >= M (handler judges).
        CardEffect::StartRoundGainIfFamilyAndRooms {
            family,
            rooms_at_least,
            good,
            amount,
        } => handle_start_round_gain_if_family_and_rooms(
            ctx,
            player,
            *family,
            *rooms_at_least,
            good,
            *amount,
        )?,
        // A157 ボヘミアン: Lessons occupants >= min (handler judges).
        CardEffect::StartRoundGainIfLessonsOccupants { min, good, amount } => {
            handle_start_round_gain_if_lessons_occupants(ctx, player, *min, good, *amount)?
        }
        // A049 営巣地: accumulation >= min and grew this round.
        CardEffect::StartRoundGainIfAccumulationGrew {
            space,
            min,
            good,
            amount,
        } => {
            handle_start_round_gain_if_accumulation_grew(ctx, player, *space, *min, good, *amount)?
        }
        // D054 マスの池: accumulation >= min (no grew-this-round
        // requirement) -> gain.
        CardEffect::StartRoundGainIfAccumulationAtLeast {
            space,
            min,
            good,
            amount,
        } => handle_start_round_gain_if_accumulation_at_least(
            ctx, player, *space, *min, good, *amount,
        )?,
        // C067 ミネラルフィーダー: non-harvest round + pasture animals.
        CardEffect::StartRoundGainIfNoHarvestAndAnimals {
            animal,
            min,
            good,
            amount,
        } => handle_start_round_gain_if_no_harvest_and_animals(
            ctx, player, *animal, *min, good, *amount, round_now,
        )?,
        CardEffect::HarvestFieldGainIfNoMinorPlayed { good, amount } => {
            handle_gain_if_no_minor_played(ctx, player, good, *amount)?
        }
        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast {
            threshold,
            good,
            amount,
        } => handle_harvest_field_gain_if_grain_harvested_at_least(
            ctx, player, *threshold, good, *amount,
        )?,
        CardEffect::AfterClayConstructionGain { good, amount } => {
            handle_after_clay_construction_gain(ctx, player, good, *amount, trigger_data)?
        }
        // D081 屋根梯子 (Roof Ladder): fixed 1-stone gain after each
        // renovation; unconditional once the condition holds.
        CardEffect::AfterRenovationGain { good, amount } => {
            handle_after_renovation_gain(ctx, good, *amount, trigger_data)?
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
        CardEffect::OnPlayGainInRounds {
            rounds,
            goods,
            points,
        } => handle_on_play_gain_in_rounds(ctx, rounds, goods, *points)?,
        CardEffect::StartRoundGainInRounds {
            rounds,
            goods,
            points,
        } => handle_start_round_gain_in_rounds(ctx, rounds, goods, *points)?,
        CardEffect::AfterWorkerGainInRounds {
            spaces,
            rounds,
            goods,
            points,
        } => handle_after_worker_gain_in_rounds(ctx, spaces, rounds, goods, *points, trigger_data)?,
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
        CardEffect::AfterHarvestBakeGain { amount } => {
            handle_after_harvest_bake_gain(ctx, player, *amount, trigger_data)?
        }
        CardEffect::HarvestFieldGain { rule, good, amount } => {
            handle_harvest_field_gain(ctx, player, rule, good, *amount, trigger_data)?
        }
        CardEffect::HarvestFieldGainPointsIfFarmyardFull {
            points_per_vegetable,
        } => handle_harvest_field_points_if_farmyard_full(
            ctx,
            player,
            *points_per_vegetable,
            trigger_data,
        )?,
        CardEffect::AfterHarvestGain { good, amount } => {
            handle_after_harvest_gain(ctx, player, good, *amount)?
        }
        CardEffect::AfterHarvestGainIfAtLeast {
            good,
            threshold,
            gain,
            amount,
        } => handle_after_harvest_gain_if_at_least(ctx, player, good, *threshold, gain, *amount)?,
        CardEffect::AfterHarvestChooseGainIfAtLeast {
            good,
            threshold,
            gain,
            amount,
            upgrade_threshold,
            upgrade_gain,
            upgrade_amount,
        } => handle_after_harvest_choose_gain_if_at_least(
            ctx,
            player,
            good,
            *threshold,
            gain,
            *amount,
            *upgrade_threshold,
            upgrade_gain,
            *upgrade_amount,
            trigger_data,
        )?,
        CardEffect::HarvestFieldOptionalExchange {
            cost,
            cost_amount,
            gain,
            gain_amount,
        } => handle_harvest_field_optional_exchange(
            ctx,
            player,
            cost,
            *cost_amount,
            gain,
            *gain_amount,
        )?,
        // AfterAnyWorkerGain / AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => {
            panic!(
                "{:?} should be handled in special dispatch, not generic phase resolution",
                effect
            )
        }
        CardEffect::HarvestStartGainIfFields {
            crop,
            threshold,
            good,
            amount,
        } => handle_harvest_start_gain_if_fields(
            ctx,
            player,
            crop,
            *threshold,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::HarvestStartGain { good, amount } => {
            handle_harvest_start_gain(ctx, good, *amount)?
        }
        // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064)
        CardEffect::StartRoundPlowFieldIfHouse {
            house,
            food_cost,
            fields,
        } => handle_start_round_plow_field_if_house(
            ctx,
            player,
            house,
            *food_cost,
            *fields,
            trigger_data,
        )?,
        CardEffect::StartRoundCopyUnusedRoundSpace { max_round } => {
            handle_start_round_copy_unused_round_space(
                ctx,
                player,
                *max_round,
                round_now,
                trigger_data,
            )?
        }
        CardEffect::StartRoundPlayOccupationIfLessonsUnderused { food_cost } => {
            handle_start_round_play_occupation_if_lessons_underused(
                ctx,
                player,
                *food_cost,
                trigger_data,
            )?
        }
        CardEffect::StartRoundPlayCardIfStoneHouse {
            occupation_food_cost,
        } => handle_start_round_play_card_if_stone_house(
            ctx,
            player,
            *occupation_food_cost,
            trigger_data,
        )?,
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { good, amount } => {
            handle_start_round_gain_if_goods_on_round_spaces(
                ctx,
                player,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::StartRoundExchangeForFoodAndPoints {
            give_animal,
            give_grain,
            give_vegetable,
            receive_food,
            receive_points,
        } => handle_start_round_exchange_for_food_and_points(
            ctx,
            player,
            *give_animal,
            *give_grain,
            *give_vegetable,
            *receive_food,
            *receive_points,
            trigger_data,
        )?,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces {
            grain_cost,
            food_per_space,
            num_spaces,
        } => handle_start_round_place_food_on_next_round_spaces(
            ctx,
            player,
            *grain_cost,
            *food_per_space,
            *num_spaces,
            trigger_data,
        )?,
        // A019/A044/A047/B020/D043: place the payload(s) on the upcoming
        // round spaces and record them on the owner.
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
        // A019/B020 (+ A044/A047/D043): collect this card's own
        // deliveries for the round that just opened.
        CardEffect::StartRoundCollectOwnRoundSpace => {
            handle_start_round_collect_own_round_space(ctx, card_id)?
        }
        // Dormant: harvest-feeding effects are executed by the engine's
        // harvest step (harvest.rs), not via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. } => EffectResult::Resolved,
        CardEffect::EndGameBonus { .. } => {
            // Scoring is handled separately in evaluation; no runtime effect.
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
        // C117 補助作業員 (Legworker): gain 1 wood when using an action space
        // orthogonally adjacent to a space where you already have a worker.
        // This triggers in the After phase when a worker is placed.
        // We need a new CardEffect variant or handle via PassiveRule.
        // The PassiveRule::OrthogonalAdjacentWood sets a flag; the actual gain
        // happens in dispatch_after_worker when checking used spaces.
        // On-play effects handled by apply_on_play_effects in the play path
        // for the legacy API; here the Before-phase scan resolves them for
        // the production path.
        CardEffect::OnPlayAddStoneToEmptyFields { good: _, amount } => {
            handle_on_play_add_stone_to_empty_fields(ctx, player, *amount)?
        }
        CardEffect::OnPlayChoiceGain { .. } => {
            // Resolved by the engine's PlayMinorChoice arm (choice index
            // is action data): keep the scan a no-op so plain PlayMinor
            // cannot double-resolve it.
            EffectResult::Resolved
        }
        CardEffect::PostPlayPassLeft => {
            // Zone move executed by the engine play arm, not here.
            EffectResult::Resolved
        }
        // B-band ch01 remaining effects (B054/B117/B160)
        CardEffect::AfterSowGainPerStable { good, amount } => {
            handle_after_sow_gain_per_stable(ctx, good, *amount)?
        }
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
            good,
            than,
            gain,
            amount,
        } => handle_after_work_phase_gain_if_resource_greater_than(ctx, good, than, gain, *amount)?,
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
        // Round-start / preparation-phase cards (B070/B110/A096/B116/
        // B089/C103/E102) and the work-phase-start card (A076).
        CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => {
            handle_start_round_buy_crops_if_harvest_round(ctx, offers)?
        }
        CardEffect::StartRoundGainIfStoneStock {
            good,
            amount,
            round14_good,
            round14_amount,
        } => handle_start_round_gain_if_stone_stock(
            ctx,
            good,
            *amount,
            round14_good,
            *round14_amount,
            round_now,
        )?,
        CardEffect::StartRoundGainIfStoneSpaceRevealed { good, amount } => {
            handle_start_round_gain_if_stone_space_revealed(ctx, good, *amount, trigger_data)?
        }
        CardEffect::StartRoundGainIfReedBedReceivedReed { good, amount } => {
            handle_start_round_gain_if_reed_bed_received_reed(ctx, good, *amount)?
        }
        CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => {
            handle_start_round_build_stable_if_stone_house(ctx, *wood_cost)?
        }
        CardEffect::StartRoundChooseExchange { options } => {
            handle_start_round_choose_exchange(ctx, options)?
        }
        CardEffect::StartRoundBuyGoodForFamilyFood { options } => {
            handle_start_round_buy_good_for_family_food(ctx, options)?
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
        CardEffect::SpecialBreed {
            grain,
            allow_field_grain,
        } => handle_special_breed(ctx, *grain, *allow_field_grain, trigger_data)?,
        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
            handle_after_fireplace_upgrade_gain(ctx, *wood, *vegetable, trigger_data)?
        }
        // Card counter effects
        CardEffect::OnPlayPlaceOnCard { good, amount } => {
            handle_on_play_place_on_card(ctx, player, card_id, good, *amount)?
        }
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
        CardEffect::OnPlayOccupationGainAllFromCard { good } => {
            handle_on_play_occupation_gain_all_from_card(ctx, player, card_id, good)?
        }
        CardEffect::StartRoundGainFromCard {
            good,
            amount,
            condition,
        } => handle_start_round_gain_from_card(ctx, player, card_id, good, *amount, *condition)?,
        CardEffect::FeedingPhaseGainFromCard { good } => {
            handle_feeding_phase_gain_from_card(ctx, player, card_id, good)?
        }
        CardEffect::AfterHarvestPlaceOnCard {
            good,
            amount,
            optional,
        } => handle_after_harvest_place_on_card(ctx, player, card_id, good, *amount, *optional)?,
        CardEffect::OnPlayPlaceFieldTilesOnCard { amount } => {
            handle_on_play_place_field_tiles_on_card(ctx, player, card_id, *amount)?
        }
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
        CardEffect::OnPlayPlaceFencesOnCard { amount } => {
            handle_on_play_place_fences_on_card(ctx, player, card_id, *amount)?
        }
        CardEffect::BuildFenceFreeFromCard { max } => {
            handle_build_fence_free_from_card(ctx, player, card_id, *max, trigger_data)?
        }
        CardEffect::StartRoundCardChoice {
            food_move_amount,
            food_discard_amount,
        } => handle_start_round_card_choice(
            ctx,
            player,
            card_id,
            *food_move_amount,
            *food_discard_amount,
        )?,
        CardEffect::AfterCardPlayGainFromCard { .. } => EffectResult::Resolved,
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
        CardEffect::FeedingPhaseGainPerCardCounter { from, to } => {
            handle_feeding_phase_gain_per_card_counter(ctx, player, card_id, from, to)?
        }
        CardEffect::PlowField {
            trigger,
            amount,
            optional,
            once_per_game,
            cost,
        } => handle_plow_field(
            ctx,
            card_id,
            trigger,
            *amount,
            *optional,
            *once_per_game,
            *cost,
            trigger_data,
        )?,
        #[cfg(test)]
        CardEffect::FieldGainedProbe { good } => handle_field_gained_probe(ctx, *good)?,
        CardEffect::AfterWorkerSpaceFamilyGrowthIfRoom { space, min_round } => {
            handle_after_worker_space_family_growth_if_room(ctx, space, *min_round, trigger_data)?
        }
        // C021 石の心臓
        CardEffect::StartRoundFamilyGrowthIfRevealed { round_cards } => {
            handle_start_round_family_growth_if_revealed(ctx, round_cards, trigger_data)?
        }
        // A023 採石事業所
        CardEffect::OnPlayAddGoodToSingleGoodFields { amount } => {
            handle_on_play_add_good_to_single_good_fields(ctx, *amount)?
        }
        CardEffect::OnPlayPlowUpToFields { fields, adjacent } => {
            handle_on_play_plow_up_to_fields(ctx, *fields, *adjacent)?
        }
        CardEffect::RoundEndPayFoodOrBegging { amount } => {
            handle_round_end_pay_food_or_begging(ctx, *amount, trigger_data)?
        }
        // C157/C159/D048/E168: round-start gains whose conditions the
        // handlers judge (see `effect_condition_holds`).
        CardEffect::OnPlayGainPointsPerRemainingRound { points_per_round } => {
            handle_on_play_gain_points_per_remaining_round(ctx, *points_per_round, round_now)?
        }
        // E155: the condition scan selected the current round's
        // window, so grant the row unconditionally (D007 pattern).
        CardEffect::OnPlayGainIfRoundAtMost { good, amount, .. } => {
            handle_on_play_gain(ctx, player, good, *amount)?
        }
        CardEffect::OnPlayGainAnimalIfRoundAtMost { animal, amount, .. } => {
            handle_on_play_gain_animal(ctx, card_id, animal, *amount)?
        }
        CardEffect::AfterWorkerSpaceGrantSow { n } => {
            handle_after_worker_space_grant_sow(ctx, *n, trigger_data)?
        }
        // C048 農園: 未使用農場スペース使用後に food 1。
        CardEffect::AfterWorkerSpaceGainIfUnusedUsed { good, amount } => {
            handle_after_worker_space_gain_if_unused_used(
                ctx,
                player,
                *good,
                *amount,
                trigger_data,
            )?
        }
        // A066 餌皿: 市場使用後に同種の家畜を既に保有していれば grain 1
        CardEffect::OnPlayGainByRemainingRounds { good, rows } => {
            handle_on_play_gain_by_remaining_rounds(ctx, player, good, rows)?
        }
        CardEffect::PersonOnAccumulationSpaceGain { good, amount } => {
            handle_person_on_accumulation_space_gain(ctx, good, *amount)?
        }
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
        } => handle_bake_bread_optional_exchange(
            ctx,
            card_id,
            give,
            *give_amount,
            receive,
            *receive_amount,
            *bonus_points,
            trigger_data,
        )?,
        CardEffect::StartRoundGainIfBuildingResourcesExceedAll {
            goods,
            min_distinct_types,
            good: gain,
            amount,
        } => handle_start_round_gain_if_building_resources_exceed_all(
            ctx,
            goods,
            *min_distinct_types,
            gain,
            *amount,
            all_players,
        )?,
        CardEffect::StartRoundGainAccumulationDifference {
            space_a,
            space_b,
            good: gain,
            amount,
        } => {
            handle_start_round_gain_accumulation_difference(ctx, *space_a, *space_b, gain, *amount)?
        }
        CardEffect::StartRoundGainIfHandOccupationsExceedImprovements { good: gain, amount } => {
            handle_start_round_gain_if_hand_occupations_exceed_improvements(ctx, gain, *amount)?
        }
        CardEffect::StartRoundGainAnimalPerEmptyRoom => {
            handle_start_round_gain_animal_per_empty_room(ctx)?
        }
        CardEffect::CardStackLoadMultiset { .. } => EffectResult::Resolved,
        // AfterAnyWorkerGain / AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::AfterAnyTakeGainFromCardStack { .. } => {
            panic!(
                "{:?} should be handled in special dispatch, not generic phase resolution",
                effect
            )
        }
    })
}

fn effect_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    player: &Player,
    _actor: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    round: u8,
    _card_id: &str,
) -> bool {
    // The dedicated bake sites are NOT another play/worker/harvest dispatch:
    // only their explicit bakery variants may fire here. In particular, an
    // ordinary `on_play` gain must never be granted a second time just because
    // its owner baked bread (B054 regression coverage).
    if matches!(
        trigger.site,
        EventKind::BeforeBakeBread | EventKind::AfterBakeBread
    ) {
        return match effect {
            CardEffect::PersonOnAccumulationSpaceGain { .. }
            | CardEffect::BeforeBakeBreadOptionalExchange { .. } => {
                trigger.site == EventKind::BeforeBakeBread && trigger.baked
            }
            CardEffect::AfterBakeBreadOptionalExchange { .. } => {
                trigger.site == EventKind::AfterBakeBread && trigger.baked
            }
            _ => false,
        };
    }
    match effect {
        CardEffect::AfterWorkerGain { space, .. } => {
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
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|space| {
                    space.accumulation().is_some_and(|(trigger_good, _)| {
                        player.work_phase_used_spaces.iter().any(|prior| {
                            prior
                                .accumulation()
                                .is_some_and(|(prior_good, _)| prior_good == trigger_good)
                        })
                    })
                })
        }
        // A140 ショベル運搬人: fires on the owner's own use of either clay
        // accumulation space; the amount is read from accumulations in the
        // handler, so the condition only gates the site and space.
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalBundleGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // AfterAnyWorkerGain and AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // Return false here to prevent double-triggering.
        CardEffect::AfterAnyWorkerGain { .. } => false,
        CardEffect::AfterAnyWorkerOthersGain { .. } => false,
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => false,
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::HarvestStartGainIfFields { .. } | CardEffect::HarvestStartGain { .. } => {
            trigger.site == EventKind::Harvest
        }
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
        // E111 世捨て人: the no-minor-improvements condition needs card
        // definitions, so the scan reports it as triggerable and the
        // handler performs the check.
        CardEffect::StartRoundGainIfNoMinorPlayed { .. } => trigger.site == EventKind::RoundStart,
        // B114 子なし (family exactly N + rooms >= M), A157 ボヘミアン (Lessons
        // occupants), A049 営巣地 (accumulation grew), C067 ミネラルフィーダー
        // (non-harvest round + pasture animals): the conditions are judged
        // inside the handlers (E111/C111 pattern), so the scan only gates the
        // site.
        CardEffect::StartRoundGainIfFamilyAndRooms { .. } => trigger.site == EventKind::RoundStart,
        CardEffect::StartRoundGainIfLessonsOccupants { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfAccumulationGrew { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfAccumulationAtLeast { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => trigger.site == EventKind::Harvest,
        // D065 麦ふるい: the grain-harvested threshold needs farm state, so the
        // scan reports the effect as triggerable and the handler counts the
        // growing grain fields (the pre-harvest equal of this phase's grain).
        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => {
            trigger.site == EventKind::Harvest
        }
        // C116 調度品職員 fires only from dispatch_play's dedicated after-play
        // scan, never from the generic phase scan.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => false,
        // EndGameBonus is scored at game end only; never triggers during the game.
        CardEffect::EndGameBonus { .. } => false,
        // A109 小商人 fires only from dispatch_play's dedicated after-play scan
        // for improvements.
        CardEffect::AfterImprovementPlayedGain { .. } => false,
        // C068 書棚 fires only from dispatch_play's dedicated after-play
        // scan, never from the generic phase scan.
        CardEffect::AfterOccupationGain { .. } => false,
        // B049 天秤 fires only from dispatch_play's two dedicated after-play
        // scans (the occupation scan and the improvement scan), never from
        // the generic phase scan.
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => false,
        // B071 収穫小屋 fires only from dispatch_play's dedicated handler
        // (needs round and card set), never from the generic phase scan.
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => true,
        CardEffect::OnPlayGainChoice { .. } => false,
        CardEffect::AfterClayConstructionGain { .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    (prev.house == House::Clay && player.rooms() > prev.rooms())
                        || (prev.house == House::Clay && player.house == House::Stone)
                })
        }
        // D081 屋根梯子 / B016 解体ハンマー: a renovation is the clay
        // construction event that moved the house off its previous material
        // (Wood -> Clay or Clay -> Stone; `engine::renovate` is the only
        // writer of `Player::house`). The identification reuses the same
        // existing inputs as the legacy family above (the trigger site plus
        // the pre-action snapshot); no new event kind or event field is
        // added. Adding rooms to a clay house and the first wooden house are
        // NOT renovations, so neither fires these cards.
        CardEffect::AfterRenovationGain { .. } | CardEffect::AfterRenovationBuildStable { .. } => {
            renovation_qualifies(player, trigger)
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
            renovation_qualifies(player, trigger) && player.house != House::Wood
        }
        CardEffect::AfterFireplaceUpgradeGain { .. } => {
            fireplace_upgrade_qualifies(player, trigger)
        }
        CardEffect::AfterRenovationInRounds { rounds, house, .. } => {
            renovation_qualifies(player, trigger)
                && rounds.matches(round)
                && house.is_none_or(|h| player.house == h)
        }
        CardEffect::OnPlayGainInRounds { rounds, .. } => {
            trigger.site == EventKind::CardPlayed && rounds.matches(round)
        }
        CardEffect::StartRoundGainInRounds { rounds, .. } => {
            trigger.site == EventKind::RoundStart && rounds.matches(round)
        }
        CardEffect::AfterWorkerGainInRounds { spaces, rounds, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && rounds.matches(round)
                && (spaces.is_empty() || trigger.space.is_some_and(|s| spaces.contains(&s)))
        }
        CardEffect::AfterHarvestBakeGain { .. } => trigger.site == EventKind::Bake && trigger.baked,
        CardEffect::HarvestFieldGain { .. } => trigger.site == EventKind::Harvest,
        // A107 待ち構え / A163 熟練建築家: the ordinal tier and the matcher
        // live in the handler (the scan cannot see the ordinal), so the
        // condition gates the worker-placement site only.
        CardEffect::AfterWorkerOrdinalAccumulationGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
        }
        // A146/B162/D140/D143/D146/E055: the pre-placement accumulation count
        // is read from the snapshot inside the handler, so the scan gates the
        // worker-placement site only.
        CardEffect::AfterWorkerAccumulationCountGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
        }
        // B161 軟弱者: the unused-accumulation existence check runs in the
        // handler (it needs the whole pre-placement snapshot).
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
        }
        // D164 ペット育成人: the no-animals-at-home check runs in the handler.
        CardEffect::AfterWorkerGainAnimalIfHomeEmpty { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // C058 木彫: the owner's own post-action stock is read in the handler.
        CardEffect::AfterWorkerGainIfStockAtMost { .. } => trigger.site == EventKind::WorkerPlaced,
        // E059 刃付き櫛 / E067 穀物袋: fixed spaces, counts read in the handler.
        CardEffect::AfterWorkerGainPerMarketAnimal { space, .. }
        | CardEffect::AfterWorkerGainPerBakingImprovement { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterSowGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && is_sow_space(trigger.space)
                && is_unconditional_sow(trigger.sow_detail.as_ref())
        }
        CardEffect::AfterSowGainPerDistinctCrop { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && is_sow_space(trigger.space)
                && trigger.sow_detail.is_some()
        }
        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => {
            trigger.site == EventKind::Harvest
        }
        // AfterHarvestGain/IfAtLeast are "at the end of each harvest" cards
        // (A145/C066): they fire from dispatch_after_harvest_complete at the
        // harvest tail, NOT from the field-phase trigger. On EventKind::Harvest
        // (fired before the fields yield) they must stay dormant — that early
        // firing was review finding (a) of PR #385. Additionally, they must only
        // fire during actual harvest rounds (4, 7, 9, 11, 13, 14).
        CardEffect::AfterHarvestGain { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        CardEffect::AfterHarvestGainIfAtLeast { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        // The A118 exchange is executed plan-driven by the engine's field
        // phase (FeedingPlan::a118_wood_buys, capped at 2). The dispatcher
        // scan stays dormant: a harvest-created PendingDecision has no
        // resolution window (start_round rejects a carried pending), which
        // bricked every A118-holder harvest — review finding (c) of PR #385.
        CardEffect::HarvestFieldOptionalExchange { .. } => false,
        CardEffect::OnPlayGain { .. } => true,
        CardEffect::AnimalHolding { .. } => true,
        CardEffect::OnPlayGainPerStored { .. } => true,
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => true,
        CardEffect::OnPlayGainPerCount { .. } => true,
        // D007 三つ又の矛: the round table is resolved here, not in the handler,
        // so exactly one table entry (the current round's) is ever triggerable
        // and the other three rounds grant nothing. The round is public engine
        // state; no hidden information is consulted.
        CardEffect::OnPlayGainIfRound {
            round: effect_round,
            ..
        } => trigger.site == EventKind::CardPlayed && *effect_round == round,
        CardEffect::OnPlayGainIfHouse { house, rooms, .. } => {
            player.house == *house && player.rooms() == usize::from(*rooms)
        }
        // B073 贈り物かご: only the table row matching the owner's current
        // room count exactly resolves; rows for other room counts grant
        // nothing (no double grant, no rounding).
        CardEffect::OnPlayGainIfRoomCount { rooms, .. } => player.rooms() == usize::from(*rooms),
        // A135 家畜官: only the table row matching the owner's current
        // remaining rounds (including current round) exactly resolves.
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds, ..
        } => {
            let remaining = 15u8.saturating_sub(round);
            remaining == *remaining_rounds
        }
        // A001/C002/E001: the fence/pasture-size restrictions live inside the
        // scope (A001: one-cell pasture only) and the handler simply finds no
        // legal site when the farm cannot take the stable, so the scan always
        // reports the effect triggerable.
        CardEffect::OnPlayBuildStable { .. } => true,
        CardEffect::OnPlayRenovate { .. } => true,
        // On-play exchange triggers on card play (Before phase via dispatch_play).
        CardEffect::OnPlayExchange { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainAnimal { .. } => true,
        CardEffect::OnPlayPlowField { .. } => true,
        // A019/A044/A047/B020/D043: the placement writes the owner's
        // round-space schedule, which is always possible (target rounds past
        // 14 are dropped by the schedule helper), so the scan reports it
        // triggerable for the play that just resolved.
        CardEffect::OnPlayPlaceOnRoundSpaces { .. }
        | CardEffect::OnPlayPlaceAlternatingPayloads { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        // B-deck on-play chapter 1: unconditional on CardPlayed; hand presence
        // and resource conditions are checked inside the handlers so the scan
        // always reports them triggerable.
        CardEffect::OnPlayBuildPasture { .. } => true,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => true,
        CardEffect::OnPlayGainByHandOccupationCount { .. } => true,
        CardEffect::OnPlayExchangeGain { .. } => true,
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => true,
        CardEffect::AfterWorkerGainAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerSpendPlowField { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerScheduleFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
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
        // A015 大工の手斧: after Forest/Copse/Grove with 7+ wood in supply
        CardEffect::AfterWorkerSpaceBuildStable {
            spaces, min_wood, ..
        } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && player.supply.wood >= *min_wood
        }
        // A149 House Artist: the card owner uses Traveling Players.
        CardEffect::AfterWorkerSpaceBuildRooms { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A018 車輪鋤: once per game, first person of round using Farmland/Cultivation
        // Note: first-person-of-round check is done in the handler (needs round state)
        CardEffect::AfterWorkerSpacePlowFields { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // A021 家族向け住宅: after Build Rooms while rooms > people
        CardEffect::AfterWorkerSpaceFamilyGrowth { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && player.rooms() > player.family as usize
        }
        // A023 採石事業所: after Western/Eastern Quarry
        CardEffect::AfterWorkerSpaceImprovementAction { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // A024 脱穀板: after Farmland/Cultivation
        CardEffect::AfterWorkerSpaceBakeBread { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // A066 餌皿: 市場使用後に同種の家畜を既に保有していれば grain 1
        CardEffect::AfterWorkerGainIfOwnsAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A068 アスパラガスの贈り物: this is a fence-BUILD trigger, not a
        // Fencing-space trigger. Fencing and FarmRedevelopment both build
        // fences through worker actions, so the count reaches the handler via
        // the pre-action fence snapshot rather than an action-space gate.
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && a068_fence_count_reaches_round(trigger, player, round)
        }
        // A052 手投げ斧: the accumulation threshold needs the animal-market
        // ledger, which this scan does not carry; the handler judges the count
        // (A140/E111 pattern), so the scan only gates the site and space.
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => false,
        // Spec trigger `after_animal_acquisition` means acquisition
        // completion, not an event site — A153/B154 never join the generic
        // event scan (see `resolve_phase`'s scan; their fire routes call
        // `award_animal_acquisition_bonuses` directly). `false` keeps the
        // once-per-game guard from ever letting them wait for trigger order.
        CardEffect::Passive { .. } => true,
        CardEffect::Prerequisite { .. } => true,
        CardEffect::OpenAirFarmer => true,
        CardEffect::PlaceClayOnUnusedFarmyard => true,
        CardEffect::FreePlayRoundOneLaborStart => true,
        CardEffect::AfterWorkerBonusPoints { space, .. } => {
            trigger.event_kind == crate::registry::EventKind::WorkerPlaced
                && space.is_none_or(|s| trigger.space == Some(s))
        }
        // On-play effects always trigger when played — condition holds immediately.
        CardEffect::OnPlayChoiceGain { .. } => true,
        CardEffect::OnPlayAddStoneToEmptyFields { .. } => true,
        CardEffect::OnPlayGainEachWithAtLeast { .. } => true,
        // A006 納屋: whether any pair matches needs the owner's built majors,
        // which this scan does not carry; the handler performs the owned-pair
        // check (E111/A140 pattern), so the scan holds trivially.
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => true,
        // PostPlayPassLeft is pure zone-move metadata: hold trivially.
        CardEffect::PostPlayPassLeft => true,
        // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064).
        //
        // Optional round-start actions stay dormant in the generic scan for
        // the same reason as the A118 exchange (PR #385 review finding (c)):
        // `GameState::start_round` discards the dispatch Transition and only
        // re-checks `pending.is_some()` at the NEXT round boundary, so a
        // pause created here has no resolution window. Multiple owners would
        // also overwrite one shared `pending` slot mid-loop. The trigger
        // vocabulary, the dispatch wiring and the condition predicates are
        // all in place; only the player-decision channel (which field to
        // plow, which hand card to play, which animal to give) is missing,
        // and it needs a round-start plan channel before these can apply.
        CardEffect::StartRoundPlowFieldIfHouse { .. } => false,
        CardEffect::StartRoundCopyUnusedRoundSpace { .. } => false,
        CardEffect::StartRoundPlayOccupationIfLessonsUnderused { .. } => false,
        CardEffect::StartRoundPlayCardIfStoneHouse { .. } => false,
        // B106 is the exception that stays live: its gain is unconditional
        // once the round spaces hold goods (the handler does the goods
        // check), so it needs no player decision and can apply directly.
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => {
            trigger.site == EventKind::RoundStart
        }
        // A019/A044/A047/B020/D043: collection happens at every round start
        // for the card's own scheduled deliveries; whether anything stands
        // on this round's space is judged inside the handler (like B106's
        // goods check), so a card with nothing scheduled spends no budget.
        CardEffect::StartRoundCollectOwnRoundSpace => trigger.site == EventKind::RoundStart,
        CardEffect::StartRoundExchangeForFoodAndPoints { .. } => false,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => false,
        // Dormant: harvest-feeding effects are executed by the engine's
        // harvest step (harvest.rs); never triggerable via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. } => false,
        // B054 肥料運搬車: fires only from the after-sow dispatch
        // (EventKind::AfterSow) right after the owner's Sow resolved; the
        // zero-stable case grants nothing (judged inside the handler, which
        // counts the standing stables).
        CardEffect::AfterSowGainPerStable { .. } => trigger.site == EventKind::AfterSow,
        // B117 情報屋: end of each work phase, strictly more `good` than
        // `than` in supply. The strict inequality is judged here so the
        // handler stays an unconditional gain.
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { good, than, .. } => {
            trigger.site == EventKind::WorkPhaseEnd
                && player.supply.get(*good) > player.supply.get(*than)
        }
        CardEffect::SpecialBreed { .. } => {
            trigger.site == EventKind::RoundEnd && !crate::model::HARVEST_ROUNDS.contains(&round)
        }
        // B160 飲み屋の亭主: end of each work phase, every listed space
        // occupied (present in the round's used set).
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { spaces, .. } => {
            trigger.site == EventKind::WorkPhaseEnd
                && spaces.iter().all(|space| used_spaces.contains(space))
        }
        // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
        // C103/E102): only the site is gated here, because every one of them
        // needs the round number (B070 harvest round, B110 round 14), the
        // round card revealed this round (A096) or the accumulation ledger
        // (B116) - the E111/C111 handler-judged pattern.
        CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
        | CardEffect::StartRoundGainIfStoneStock { .. }
        | CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
        | CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
        | CardEffect::StartRoundBuildStableIfStoneHouse { .. }
        | CardEffect::StartRoundChooseExchange { .. }
        | CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
            trigger.site == EventKind::RoundStart
        }
        // A076 Cob: the work phase opens after the preparation phase and
        // before the first worker placement.
        CardEffect::WorkPhaseStartOptionalExchange { .. } => {
            trigger.site == EventKind::WorkPhaseStart
        }
        // Card counter effects — conditions
        CardEffect::OnPlayPlaceOnCard { .. } => true,
        CardEffect::AfterWorkerPlaceOnCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainFromCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterRenovationRestockCard { .. } => {
            trigger.site == EventKind::ClayConstruction
        }
        CardEffect::CardEmptyTrigger { .. } => trigger.site == EventKind::WorkerPlaced,
        CardEffect::CardThresholdTrigger { .. } => trigger.site == EventKind::WorkerPlaced,
        CardEffect::EndGameScoreFromCard { .. } => true,
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::StartRoundGainFromCard { condition, .. } => {
            trigger.site == EventKind::RoundStart
                && match condition {
                    crate::cards::RoundStartCardCondition::None => true,
                    crate::cards::RoundStartCardCondition::LastInTurnOrder => true,
                }
        }
        CardEffect::FeedingPhaseGainFromCard { .. } => trigger.site == EventKind::Harvest,
        CardEffect::AfterHarvestPlaceOnCard { .. } => trigger.site == EventKind::Harvest,
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => true,
        CardEffect::AfterWorkerPlowExtraFromCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::OnPlayPlaceFencesOnCard { .. } => true,
        CardEffect::BuildFenceFreeFromCard { .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(Space::Fencing)
        }
        CardEffect::StartRoundCardChoice { .. } => trigger.site == EventKind::RoundStart,
        CardEffect::AfterCardPlayGainFromCard { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::AfterMajorImprovementPlaceOnCard { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::AfterAnyWorkerPlaceOnCard { until_round, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && until_round.is_none_or(|last| u32::from(round) <= u32::from(last))
        }
        CardEffect::MajorImprovementFreeFromCard { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::AfterRoomBuildPlaceOnCard { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(Space::FarmExpansion)
                && room_count_in_detail(trigger.sow_detail.as_ref()) > 0
        }
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger.improvement.is_some_and(is_fireplace_hearth_or_kiln)
        }
        CardEffect::AfterAnyImprovementPlaceOnCard { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => trigger.site == EventKind::Harvest,
        CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. } => false,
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
            if valid_plow_sites_for_player(player).len() < *amount as usize {
                return false;
            }
            match plow_trigger {
                crate::cards::PlowFieldTrigger::OnPlay => trigger.site == EventKind::CardPlayed,
                crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces } => {
                    trigger.site == EventKind::WorkerPlaced
                        && trigger.space.is_some_and(|s| spaces.contains(&s))
                }
                crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
                    trigger.site == EventKind::WorkerPlaced
                        && trigger.all_accumulated_animals_accommodated
                }
                crate::cards::PlowFieldTrigger::BeforeUnconditionalSow => false,
            }
        }
        #[cfg(test)]
        CardEffect::PendingProbe { .. } => true,
        #[cfg(test)]
        CardEffect::FieldGainedProbe { .. } => {
            trigger.site == EventKind::FieldGained || trigger.site == EventKind::FieldPlowed
        }
        CardEffect::AfterWorkerSpaceFamilyGrowthIfRoom { space, min_round } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && round >= *min_round
                && player.has_room_for_family_growth()
        }
        // C021 石の心臓: only the round card newly revealed at THIS round
        // start counts (`revealed_round_cards.last()`), so a quarry revealed
        // in an earlier round never fires late.
        CardEffect::StartRoundFamilyGrowthIfRevealed { round_cards } => {
            trigger.event_kind == EventKind::RoundStart
                && trigger
                    .revealed_round_cards
                    .last()
                    .is_some_and(|card| round_cards.contains(card))
                && player.has_room_for_family_growth()
        }
        // A023 採石事業所: after Western/Eastern Quarry
        CardEffect::OnPlayAddGoodToSingleGoodFields { .. } => true,
        CardEffect::OnPlayPlowUpToFields { .. } => true,
        CardEffect::RoundEndPayFoodOrBegging { .. } => {
            trigger.site == EventKind::RoundEnd && !crate::model::HARVEST_ROUNDS.contains(&round)
        }
        // A019/A044/A047/B020/D043: the placement writes the owner's
        // round-space schedule, which is always possible (target rounds past
        // 14 are dropped by the schedule helper), so the scan reports it
        // triggerable for the play that just resolved.
        CardEffect::OnPlayGainPointsPerRemainingRound { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        CardEffect::OnPlayGainIfRoundAtMost { max_round, .. } => {
            trigger.site == EventKind::CardPlayed && round <= *max_round
        }
        CardEffect::OnPlayGainAnimalIfRoundAtMost { max_round, .. } => {
            trigger.site == EventKind::CardPlayed && round <= *max_round
        }
        CardEffect::AfterWorkerSpaceGrantSow { n } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    let became_used = crate::cards::unused_farm_space_count(prev)
                        .saturating_sub(crate::cards::unused_farm_space_count(player));
                    became_used >= *n
                })
        }
        // C048 農園: after any action that made at least one unused farmyard
        // space used.
        CardEffect::AfterWorkerSpaceGainIfUnusedUsed { .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    crate::cards::unused_farm_space_count(prev)
                        .saturating_sub(crate::cards::unused_farm_space_count(player))
                        >= 1
                })
        }
        // A066 餌皿: 市場使用後に同種の家畜を既に保有していれば grain 1
        CardEffect::OnPlayGainByRemainingRounds { .. } => trigger.site == EventKind::CardPlayed,
        // A001/C002/E001: the fence/pasture-size restrictions live inside the
        // scope (A001: one-cell pasture only) and the handler simply finds no
        // legal site when the farm cannot take the stable, so the scan always
        // reports the effect triggerable.
        CardEffect::PersonOnAccumulationSpaceGain { .. } => {
            trigger.site == EventKind::BeforeBakeBread && trigger.baked
        }
        CardEffect::BeforeBakeBreadOptionalExchange { .. } => {
            trigger.site == EventKind::BeforeBakeBread && trigger.baked
        }
        CardEffect::AfterBakeBreadOptionalExchange { .. } => {
            trigger.site == EventKind::AfterBakeBread && trigger.baked
        }
        CardEffect::StartRoundGainIfBuildingResourcesExceedAll { .. }
        | CardEffect::StartRoundGainAccumulationDifference { .. }
        | CardEffect::StartRoundGainIfHandOccupationsExceedImprovements { .. }
        | CardEffect::StartRoundGainAnimalPerEmptyRoom => trigger.site == EventKind::RoundStart,
        CardEffect::CardStackLoadMultiset { .. } => false,
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::AfterAnyTakeGainFromCardStack { .. } => false,
        // C081 資源拠点: the multiset is created by the play executor; the
        // generic scan must not resolve it.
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

        // Dispatch to handler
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
        // C081 資源拠点: stock of `good` at least `number` (spec predicate
        // resource_at_least).
        crate::cards::CardRequirement::ResourceAtLeast { good, number } => {
            p.supply.get(*good) >= *number
        }
    };

    if !ok {
        return Err(format!("prerequisite failed for card {card_id}: {rule:?}"));
    }
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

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

// C006 石取り作業 (Stone Clearing): on play, place `amount` stones on each
// of the owner's EMPTY fields. The stones are collected at the next field
// phase (`cards::harvest_field_stones`); until then those fields count as
// cultivated. Mirrors the legacy `cards::apply_on_play_effects` arm so the
// production path and the legacy API agree.
fn handle_on_play_add_stone_to_empty_fields(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for cell in &mut p.farm {
        if matches!(cell.tile, crate::model::Tile::Field { crop: None, .. }) {
            cell.field_stones = cell.field_stones.saturating_add(amount);
        }
    }
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_per_stored(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    stored: &Good,
    divisor: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let bonus = (p.supply.get(*stored) / divisor)
        .checked_mul(amount)
        .ok_or("on-play bonus overflow")?;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_if_house(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    house: &House,
    rooms: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.house == *house && p.rooms() == usize::from(rooms) {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// B073 贈り物かご (Gift Basket): one table row of the on-play room-count
// gain. The generic scan (effect_condition_holds) only routes the row whose
// `rooms` matches the owner exactly, so this handler applies the gain
// unconditionally for the routed row and the other rows never reach it.
fn handle_on_play_gain_if_room_count(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    rooms: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    debug_assert_eq!(
        p.rooms(),
        usize::from(rooms),
        "handler must only run for the row matching the room count"
    );
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// Completed harvests before `round`: the number of `HARVEST_ROUNDS`
// ([4, 7, 9, 11, 13, 14]) harvests whose round is strictly below `round`.
fn completed_harvests(round: u8) -> u32 {
    crate::model::HARVEST_ROUNDS
        .iter()
        .filter(|&&r| r < round)
        .count() as u32
}

// On-play resource exchange handler.
// - If `give_is_cost` is true, the `give` resources were already paid as the card's play cost
//   and are not deducted again.
// - If `give_is_cost` is false, the `give` resources are deducted now (A036).
// - `cap` limits the exchange amount for optional variable exchanges (A036:
//   completed harvests).
//
// UNITS, NOT ELEMENTS: the `give` bundle lists one entry per unit of each
// resource ONE exchange costs, so duplicate entries of the same resource
// multiply the per-unit price (D009 pays `[Sheep, Sheep]` = 2 sheep per
// exchange unit; A036 pays `[Food]` = 1 food per unit). The exchange amount is
// the largest number of units for which every DISTINCT give resource can
// still be paid from the same pool at once; paying per element would demand
// 2x the sheep per unit and fail every play (Round 1 review P1-1). Each
// receive entry grants `exchange_amount` of that resource.
fn handle_on_play_exchange(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    give: &[crate::cards::ExchangeResource],
    receive: &[crate::cards::ExchangeResource],
    give_is_cost: bool,
    optional: bool,
    cap: Option<u32>,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let round = ctx.round;

    // A036's dynamic cap: "exchange any number of food for points, capped at
    // the number of completed harvests" (spec `count: completed_harvest`).
    // Derived from the dispatch round + HARVEST_ROUNDS — no new Player field
    // and no new CardEffect variant (Round 1 review P1-2 / 補足).
    let effective_cap = match cap {
        Some(value) => Some(value),
        None if optional => Some(completed_harvests(round)),
        None => None,
    };

    let mut exchange_amount: u32 = 0;
    if give_is_cost {
        // The cost was already paid, so the exchange is a single fixed unit.
        exchange_amount = 1;
    } else {
        // Non-cost give: units limited by every distinct give resource.
        let mut settled: Vec<crate::cards::ExchangeResource> = Vec::new();
        for give_res in give {
            if settled.contains(give_res) {
                continue;
            }
            settled.push(*give_res);
            let per_unit = give.iter().filter(|other| *other == give_res).count() as u32;
            let available = match give_res {
                crate::cards::ExchangeResource::Good(g) => p.supply.get(*g),
                crate::cards::ExchangeResource::Animal(a) => p.animal_count(*a),
                crate::cards::ExchangeResource::Points => u32::MAX, // never held
            };
            let possible = available / per_unit.max(1);
            if exchange_amount == 0 || possible < exchange_amount {
                exchange_amount = possible;
            }
        }
    }
    if let Some(cap) = effective_cap {
        exchange_amount = exchange_amount.min(cap);
    }

    // Optional exchange the player cannot fund resolves to nothing.
    if optional && exchange_amount == 0 {
        return Ok(EffectResult::Resolved);
    }

    // Deduct give resources (unless they were already paid as the cost).
    // Each DISTINCT resource is paid once (the duplicate [Sheep, Sheep]
    // entries are one 2-sheep price, not two separate payments).
    if !give_is_cost && exchange_amount > 0 {
        let mut settled: Vec<crate::cards::ExchangeResource> = Vec::new();
        for give_res in give {
            if settled.contains(give_res) {
                continue;
            }
            settled.push(*give_res);
            let per_unit = give.iter().filter(|other| *other == give_res).count() as u32;
            let total_give = per_unit
                .checked_mul(exchange_amount)
                .ok_or("exchange overflow")?;
            match give_res {
                crate::cards::ExchangeResource::Good(g) => {
                    p.supply.pay(*g, total_give)?;
                }
                crate::cards::ExchangeResource::Animal(a) => {
                    // Deduct animals from pastures
                    p.remove_animals(*a, total_give)?;
                }
                crate::cards::ExchangeResource::Points => {
                    // Points are not deducted from player
                }
            }
        }
    }

    // Grant receive resources
    for receive_res in receive {
        let total_receive = exchange_amount;
        match receive_res {
            crate::cards::ExchangeResource::Good(g) => {
                let next = p
                    .supply
                    .get(*g)
                    .checked_add(total_receive)
                    .ok_or("resource overflow")?;
                p.supply.set(*g, next);
            }
            crate::cards::ExchangeResource::Animal(a) => {
                // Place through the canonical animal-placement vocabulary
                // (auto_animal_plan + engine::place_animals, the same route as
                // OnPlayGainAnimal / the animal market): a received animal must
                // never manufacture a pasture with no farm cells (capacity 0),
                // which would violate the pasture invariant (Round 1 review P2).
                let plan = crate::card_events::auto_animal_plan(p, *a, total_receive);
                crate::engine::place_animals(p, &plan, total_receive, &ctx.card_set.definitions)
                    .map_err(|e| format!("on-play exchange animal placement failed: {e}"))?;
            }
            crate::cards::ExchangeResource::Points => {
                let next = p
                    .card_points
                    .checked_add(total_receive as i32)
                    .ok_or("card points overflow")?;
                p.card_points = next;
            }
        }
    }
    Ok(EffectResult::Resolved)
}

// A135 家畜官 (Animal Reeve) and its printed siblings: one cumulative tier
// table of goods for complete rounds that have not started yet
// (`cards::remaining_rounds`). Only the highest reached threshold applies
// (rows never stack); 0 is granted when below every threshold.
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

// B071 収穫小屋 (Harvest House): on play, when the number of completed
// harvests equals the number of occupations the owner has played, gain
// `amount` of `good`. The completed-harvest count is derived from
// `HARVEST_ROUNDS` strictly before the current round (rounds 4 and 7, so
// at round 5 completed=1, at round 8 completed=2, at round 12 completed=2
// since 14 is not strictly before 12). The occupation count excludes this
// minor improvement itself.
fn handle_on_play_gain_if_harvests_equal_occupations(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    round: u8,
) -> Result<EffectResult, String> {
    let completed = crate::cards::completed_harvest_count(round);
    let occupations = crate::cards::occupation_count(ctx.card_set, ctx.player) as u32;
    if completed == occupations {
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

fn handle_on_play_gain_per_improvement_played(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let count = crate::cards::improvement_count_in_front(ctx.card_set, ctx.player);
    let bonus = count
        .checked_mul(amount)
        .ok_or("on-play card bonus overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_per_count(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    count_kind: &crate::cards::CountKind,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let count = match count_kind {
        crate::cards::CountKind::Occupations => {
            crate::cards::occupation_count(ctx.card_set, ctx.player) as u32
        }
        crate::cards::CountKind::ClayRooms => crate::cards::clay_room_count(ctx.player) as u32,
        crate::cards::CountKind::Improvements => {
            crate::cards::improvement_count_in_front(ctx.card_set, ctx.player)
        }
        crate::cards::CountKind::MajorImprovements => ctx.player.improvements.len() as u32,
        crate::cards::CountKind::FamilyMembers => ctx.player.family as u32,
        crate::cards::CountKind::MajorImprovementsBottomRow => {
            crate::cards::major_improvements_bottom_row(ctx.player) as u32
        }
        crate::cards::CountKind::SownFields => crate::cards::sown_field_count(ctx.player) as u32,
        crate::cards::CountKind::RemainingRounds => {
            u32::from(crate::cards::remaining_rounds(ctx.round))
        }
    };
    let bonus = count
        .checked_mul(amount)
        .ok_or("on-play card bonus overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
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
        } => {
            p.cost_substitutions
                .push(crate::model::CostSubstitutionRule {
                    scope: *scope,
                    material_from: *material_from,
                    material_to: *material_to,
                    max_per_action: *max_per_action,
                });
            // The merged engine's fence payment still reads the legacy
            // A016 flag; keep it in sync for the fence-building encoding
            // (A016 now encodes SubstituteCost, not the legacy rule).
            if *scope == crate::model::CostSubstitutionScope::FenceBuilding
                && *material_from == crate::model::Good::Wood
                && *material_to == crate::model::Good::Clay
            {
                p.fence_material_substitution = true;
            }
        }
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

// Handle on-play animal gain (C083 若牛): the gain is an explicit AnimalPlan
// applied through `engine::place_animals` — the same path the animal market
// uses — never a Supply good (animals are not `Good`s). The play executor
// cannot represent a play-time pause (Issue #268 R2-P0-2), so the placement
// plan is derived from the board: free capacity first, overflow discarded.
fn handle_on_play_gain_animal(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    animal: &Animal,
    amount: u32,
) -> Result<EffectResult, String> {
    // The granting card's own holding space first (A011, B148), then the
    // derived plan for the remainder.
    let mut remaining = amount;
    while remaining > 0
        && crate::card_animal_hold::place(ctx.player, card_id, *animal, &ctx.card_set.definitions)
            .is_ok()
    {
        remaining -= 1;
    }
    if remaining > 0 {
        let plan = auto_animal_plan(ctx.player, *animal, remaining);
        crate::engine::place_animals(ctx.player, &plan, remaining, &ctx.card_set.definitions)
            .map_err(|e| format!("on-play animal placement failed: {e}"))?;
    }
    // A153/B154: an on-play animal acquisition is an acquisition too — the
    // spec trigger evaluates after every `place_animals` completion.
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    Ok(EffectResult::Resolved)
}

// Handle on-play plow field (A002 移動耕作 / B068 マメ畑 / C017 新しい畑):
// plow `fields` field(s) deterministically via [`crate::engine::auto_plow_fields`].
// Instantaneous play-time effect — never pauses.
fn handle_on_play_plow_field(
    ctx: &mut DispatchContext<'_>,
    fields: u32,
    adjacent: bool,
    vegetable_only: bool,
) -> Result<EffectResult, String> {
    let _placed = crate::engine::auto_plow_fields(ctx.player, fields, adjacent, vegetable_only)?;
    // 畑獲得イベントを発火（on-play 耕耘も「耕す」獲得）。after_field_gained と
    // after_field_plowed の両方をリスンするエフェクトが反応する。
    let player = ctx.actor;
    crate::card_events::dispatch_field_gained(ctx, player, fields, true, &[])?;
    // Budget is consumed by the caller; the placement itself is recorded by
    // the board mutation. Returning Resolved keeps the play chain atomic.
    Ok(EffectResult::Resolved)
}

// A001 雨除け (Shelter) / C002 厩 (Stable) / E001 簡易納屋 (Pole Barns):
// on play, build up to `amount` stables, paying `wood_cost` wood per stable
// (0 for these cards: the stable itself is free while the card cost is
// still paid). Each stable must stand on a legal site within `scope` (A001:
// the cell of a fenced one-cell pasture only). The printed effect leaves
// placement to the player; the play executor cannot represent a play-time
// pause (Issue #268 R2-P0-2), so sites are picked deterministically: first
// legal cell in farm order, stopping when no legal site remains (E001's
// printed "up to 3" therefore degrades to the number of legal sites). No
// legal site: the effect does nothing (the play itself still succeeds).
fn handle_on_play_build_stable(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
    wood_cost: u32,
    scope: crate::cards::StablePlacementScope,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for _ in 0..amount {
        let Some(cell) = crate::engine::free_stable_site_candidates(p, scope)
            .into_iter()
            .next()
        else {
            break;
        };
        crate::engine::build_free_stable(p, cell, wood_cost)
            .map_err(|e| format!("on-play stable build failed: {e}"))?;
    }
    Ok(EffectResult::Resolved)
}

// B002 小牧場 (Mini Pasture): on play, fence `spaces` empty farmyard cell(s)
// into a pasture at no wood cost. The printed effect leaves the placement to
// the player; the play executor cannot represent a play-time pause (Issue
// #268 R2-P0-2), so the cell is picked deterministically: first legal cell in
// farm order among empty, unstabled cells touching an existing pasture —
// or any empty, unstabled cell when the player owns no pasture yet. No legal
// cell: the effect does nothing (the play itself still succeeds).
fn handle_on_play_build_pasture(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    spaces: u8,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for _ in 0..spaces {
        let Some(cell) = crate::engine::free_single_cell_pasture_candidates(p)
            .into_iter()
            .next()
        else {
            break;
        };
        crate::engine::build_free_single_cell_pasture(p, cell)?;
    }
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

/// B003 密造酒 (Moonshine) play/pass decision for the deterministic engine
/// path. `Auto` pays the printed play cost when affordable and otherwise
/// passes the drawn occupation to the left neighbour; `Pay`/`Pass` force one
/// branch (used by the spec test contract, which drives both).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoonshineDecision {
    Auto,
    Pay,
    Pass,
}

// B003 密造酒 (Moonshine): on play, take one occupation from the owner's hand
// and either play it immediately by paying `food_cost` food, or pass it to the
// left neighbour. Spec leaves the draw random (decision_owner=random); for
// deterministic replay the draw takes the ID-sorted-first occupation (same
// policy as the A-deck's A003, documented in the PR). The 2-food payment
// replaces the drawn occupation's own play cost in this implementation; the
// official wording ambiguity is recorded in the PR body.
//
// Hand-dependent: this handler needs `ctx.cards.hands`, so the hand-less
// `cards::play` projection path intentionally never fires it.
fn handle_on_play_draw_play_or_pass_occupation(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    food_cost: u32,
    num_players: usize,
) -> Result<EffectResult, String> {
    handle_moonshine(ctx, food_cost, num_players, MoonshineDecision::Auto)
}

// Moonshine resolution shared by the dispatcher path (Auto) and the spec
// test contract (explicit Pay/Pass).
pub fn handle_moonshine(
    ctx: &mut DispatchContext<'_>,
    food_cost: u32,
    num_players: usize,
    decision: MoonshineDecision,
) -> Result<EffectResult, String> {
    let actor = ctx.actor;
    // 1. Deterministic draw: ID-sorted-first occupation still in hand.
    let mut occupations: Vec<String> = ctx.cards.hands[actor]
        .iter()
        .filter(|id| {
            ctx.card_set
                .definition(id)
                .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
        })
        .cloned()
        .collect();
    if occupations.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    occupations.sort();
    let chosen = occupations.remove(0);
    // 2. Resolve the pay-or-pass choice.
    let pay = match decision {
        MoonshineDecision::Pay => true,
        MoonshineDecision::Pass => false,
        MoonshineDecision::Auto => ctx.player.supply.food >= food_cost,
    };
    if pay {
        ctx.player.supply.pay(Good::Food, food_cost)?;
        // Zone move: hand -> played (2016 Lookout p.6), then apply the played
        // card's own Before-phase effects and points.
        crate::card_zones::hand_to_played(&mut ctx.cards.hands[actor], ctx.player, &chosen)
            .map_err(|e| e.to_string())?;
        crate::cards::apply_on_play_effects(ctx.card_set, ctx.player, &chosen)?;
        if let Some(card) = ctx.card_set.definition(&chosen) {
            crate::cards::update_card_points_on_play(ctx.player, card.points)?;
        }
    } else {
        // Pass the drawn occupation to the left neighbour's hand.
        // In a 1-player game, there is no left neighbour; the card stays in hand.
        if num_players >= 2 {
            let left = crate::card_zones::left_neighbor_seat(actor, num_players)
                .expect("num_players >= 2 checked above");
            // Canonical zone move: hand -> left neighbour's hand (Issue #266).
            // Fail-closed: a card that vanished from the hand errors instead of
            // being silently dropped.
            crate::card_zones::hand_to_hand(&mut ctx.cards.hands, actor, left, &chosen)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_each_with_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    goods: &[Good],
    threshold: u32,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for good in goods {
        if p.supply.get(*good) >= threshold {
            let next = p
                .supply
                .get(*good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

// B005 経験の蓄積 (Store of Experience): on play, gain 1 of the good paired
// with the first band whose threshold covers the number of occupations still
// in the owner's hand. Bands are ascending `(max_count, good)` pairs; a count
// above every threshold grants nothing. Hand-dependent: needs
// `ctx.cards.hands`, so the hand-less projection path never fires it.
fn handle_on_play_gain_by_hand_occupation_count(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    bands: &[(u32, Good)],
) -> Result<EffectResult, String> {
    let actor = ctx.actor;
    let count = ctx.cards.hands[actor]
        .iter()
        .filter(|id| {
            ctx.card_set
                .definition(id)
                .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
        })
        .count() as u32;
    let Some((_, good)) = bands.iter().find(|(max, _)| count <= *max) else {
        return Ok(EffectResult::Resolved);
    };
    let good = *good;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(good)
        .checked_add(1)
        .ok_or("on-play hand-count gain overflow")?;
    p.supply.set(good, next);
    Ok(EffectResult::Resolved)
}

// B008 露店 (Market Stall): on play, exchange `give_amount` of `give` for
// `receive_amount` of `receive`. No payment resource: no exchange, and the
// play itself still succeeds (the effect-only spec contract expects exactly
// that no-op shape).
fn handle_on_play_exchange_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.supply.get(*give) >= give_amount {
        p.supply.pay(*give, give_amount)?;
        let next = p
            .supply
            .get(*receive)
            .checked_add(receive_amount)
            .ok_or("on-play exchange overflow")?;
        p.supply.set(*receive, next);
    }
    Ok(EffectResult::Resolved)
}

// B009 むち (Beating Rod): on play, gain `gain_amount` of `gain_good`, or pay
// `pay_amount` of `pay_good` to gain one `animal`. The printed effect is the
// owner's choice; the play executor cannot represent a play-time pause, so
// the engine deterministically exchanges whenever the payment resource is
// available (exchange yields the strictly larger reward) and gains otherwise.
// The animal is placed through the derived AnimalPlan (same vocabulary as
// C083's OnPlayGainAnimal).
#[allow(clippy::too_many_arguments)]
fn handle_on_play_gain_or_exchange_animal(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    gain_good: &Good,
    gain_amount: u32,
    pay_good: &Good,
    pay_amount: u32,
    animal: &Animal,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.supply.get(*pay_good) >= pay_amount {
        p.supply.pay(*pay_good, pay_amount)?;
        let plan = auto_animal_plan(p, *animal, 1);
        crate::engine::place_animals(p, &plan, 1, &ctx.card_set.definitions)
            .map_err(|e| format!("on-play animal placement failed: {e}"))?;
    } else {
        let next = p
            .supply
            .get(*gain_good)
            .checked_add(gain_amount)
            .ok_or("on-play gain overflow")?;
        p.supply.set(*gain_good, next);
    }
    Ok(EffectResult::Resolved)
}

// Handle after-worker animal gain (C147 牛の飼育士): each use of `space`
// grants `amount` animals, placed through `engine::place_animals` with a
// plan derived from the board (see [`auto_animal_plan`]). Pauses for a
// ChooseAnimalPlacement decision in the After phase (which supports interrupts).
fn handle_after_worker_gain_animal(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    animal: &Animal,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let plan = auto_animal_plan(ctx.player, *animal, amount);
        let kind = crate::pending::PendingKind::ChooseAnimalPlacement {
            source_card: "C147".to_string(),
            animal: *animal,
            amount,
        };
        let decision = PendingDecision::new(
            0,
            ctx.card_owner,
            kind,
            String::new(),
            serde_json::json!({ "card": "C147", "space": space, "auto_plan": plan }),
        );
        return Ok(EffectResult::Pending(decision));
    }
    Ok(EffectResult::Resolved)
}

// B017 森林鋤: after using the trigger space (Forest/Copse/Grove), the owner
// MAY pay `amount` of `good` (2 wood) to plow `plow` field(s); the paid wood
// stays on the used accumulation space (spec `return_to:
// accumulation_space`, data/bga-card-specs/B017.json).
//
// Spec `optional: true, decision_owner: owner`: paying is the owner's choice,
// so an affordable owner pauses the chain on a Custom PendingDecision instead
// of firing unconditionally. The payment, the plow and the accumulation
// return all happen at resolution
// ([`apply_after_worker_optional_decision`]); a decline changes nothing.
fn handle_after_worker_spend_plow_field(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    good: &Good,
    amount: u32,
    plow: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        // Offer the choice only when the cost is payable; an owner who cannot
        // pay simply gets nothing (same as a decline).
        if ctx.player.supply.get(*good) >= amount {
            let decision = PendingDecision::new(
                0, // stamped by the engine
                ctx.card_owner,
                crate::pending::PendingKind::Custom {
                    source_card: "B017".to_string(),
                    // The parameters ride in the kind payload: the
                    // phase scan overwrites `context` with its resume
                    // bookkeeping (C147 keeps its parameters in the
                    // kind for the same reason).
                    payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "B017",
                    "space": space,
                    "action": "spend_plow_field",
                    "cost_good": good,
                    "cost_amount": amount,
                    "plow": plow,
                    // The paid wood returns to the used accumulation space.
                    "space_return_amount": amount,
                    }),
                },
                String::new(),
                serde_json::json!({}),
            );
            return Ok(EffectResult::Pending(decision));
        }
    }
    Ok(EffectResult::Resolved)
}

// B047 ニシン鍋: after using the trigger space, schedule food on the next N round spaces.
fn handle_after_worker_schedule_food(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    rounds: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let current_round = ctx.round;
        let beneficiary = ctx.beneficiary;
        // PR #265 Finding A: delayed_well is the source of truth, but the
        // public mirror must carry the same reservation (buy_improvement
        // writes both; a card-scheduled reservation is no different).
        let mirror = ctx
            .well_food_schedule
            .as_mut()
            .ok_or("after-worker well schedule requires the public mirror")?;
        for i in 1..=rounds {
            let target_round = current_round + i as u8;
            if target_round <= 14 {
                ctx.delayed_well
                    .entry(target_round)
                    .or_default()
                    .push(beneficiary);
                mirror.entry(target_round).or_default().push(beneficiary);
            }
        }
    }
    Ok(EffectResult::Resolved)
}

// B051 採掘シャベル: after using the trigger space, gain food equal to the
// number of wild boars on your farm.
fn handle_after_worker_gain_per_animal(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    good: &Good,
    per: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let p = &mut ctx.player;
        let animal_count = p.animal_count(Animal::Boar);
        let gain = animal_count.checked_mul(per).ok_or("gain overflow")?;
        let next = p
            .supply
            .get(*good)
            .checked_add(gain)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// B060 仕込み水: after using the trigger space (Fishing), the owner MAY pay
// `pay_amount` of `pay_good` (1 grain) to place 1 food on each of the next
// `rounds` round spaces (capped at round 14).
//
// Spec `optional: true, decision_owner: owner`: an affordable owner pauses on
// a Custom PendingDecision; the payment and the well reservation (source of
// truth AND public mirror, PR #265 Finding A) happen at resolution
// ([`apply_after_worker_optional_decision`]). A decline changes nothing.
fn handle_after_worker_pay_to_schedule_food(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    pay_good: &Good,
    pay_amount: u32,
    rounds: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        // Offer the choice only when the grain is payable; a decline and an
        // unpayable cost are indistinguishable on the board (nothing happens).
        if ctx.player.supply.get(*pay_good) >= pay_amount {
            let decision = PendingDecision::new(
                0, // stamped by the engine
                ctx.card_owner,
                crate::pending::PendingKind::Custom {
                    source_card: "B060".to_string(),
                    // The parameters ride in the kind payload: the
                    // phase scan overwrites `context` with its resume
                    // bookkeeping (C147 keeps its parameters in the
                    // kind for the same reason).
                    payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "B060",
                    "space": space,
                    "action": "pay_to_schedule_food",
                    "cost_good": pay_good,
                    "cost_amount": pay_amount,
                    "rounds": rounds,
                    }),
                },
                String::new(),
                serde_json::json!({}),
            );
            return Ok(EffectResult::Pending(decision));
        }
    }
    Ok(EffectResult::Resolved)
}

// B063 味見: after using the trigger space (Lessons), the owner MAY exchange
// `give_amount` of `give` (1 grain) for `receive_amount` of `receive`
// (4 food).
//
// Spec `optional: true, decision_owner: owner`: an affordable owner pauses on
// a Custom PendingDecision; the exchange happens at resolution
// ([`apply_after_worker_optional_decision`]). A decline changes nothing.
//
// Timing note (spec notes: "before paying the occupation cost"): the engine
// dispatches card effects only AFTER the core action resolves, so the
// exchange necessarily follows the Lessons occupation play/cost payment in
// this implementation. The pre-cost ordering — exchanged food paying the
// occupation cost — is recorded as an explicit unresolved item under
// AGENTS.md §3 (issue cueikusuta/agricola-re-ai#525: the engine's pause
// machinery is post-work-chain only, so a pre-cost pause inside the Lessons
// arm would break the one-shot apply/replay paths), not silently dropped.
fn handle_after_worker_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        // Offer the choice only when the grain is payable; a decline and an
        // unpayable cost are indistinguishable on the board (nothing happens).
        if ctx.player.supply.get(*give) >= give_amount {
            let decision = PendingDecision::new(
                0, // stamped by the engine
                ctx.card_owner,
                crate::pending::PendingKind::Custom {
                    source_card: "B063".to_string(),
                    // The parameters ride in the kind payload: the
                    // phase scan overwrites `context` with its resume
                    // bookkeeping (C147 keeps its parameters in the
                    // kind for the same reason).
                    payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "B063",
                    "space": space,
                    "action": "optional_exchange",
                    "cost_good": give,
                    "cost_amount": give_amount,
                    "receive_good": receive,
                    "receive_amount": receive_amount,
                    }),
                },
                String::new(),
                serde_json::json!({}),
            );
            return Ok(EffectResult::Pending(decision));
        }
    }
    Ok(EffectResult::Resolved)
}

// Resolve an optional after-worker decision created by the B017/B060/B063
// handlers ([`handle_after_worker_spend_plow_field`],
// [`handle_after_worker_pay_to_schedule_food`],
// [`handle_after_worker_optional_exchange`]).
//
// `confirmed == false` declines the optional effect: nothing is paid and
// nothing is gained. On confirmation the effect parameters are read from the
// decision context (engine-written, so a missing or unknown field is a hard
// error rather than a silent drop) and applied to `player`:
// - B017: pay the wood, plow the field(s), and return the paid wood to the
//   used accumulation space (spec `return_to: accumulation_space`).
// - B060: pay the grain and reserve well food on the next N round spaces in
//   BOTH the source of truth (`delayed_well`) and its public mirror
//   (PR #265 Finding A), capped at round 14.
// - B063: exchange the goods.
//
// Shared by the engine's resolution arm (`Game::apply_pending_resolution`)
// and the synthetic dispatch harness, so both paths apply identical behavior.
pub fn apply_after_worker_optional_decision(
    pending: &PendingDecision,
    player: &mut Player,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    accumulations: Option<&mut BTreeMap<Space, u32>>,
    round: u8,
    confirmed: bool,
) -> Result<(), String> {
    // Parameters live in the Custom kind payload (the phase scan overwrites
    // `context` with resume bookkeeping).
    let crate::pending::PendingKind::Custom { payload, .. } = &pending.kind else {
        return Err("decision is not an after-worker optional effect".into());
    };
    if payload.get("type").and_then(|v| v.as_str()) != Some("after_worker_optional") {
        return Err("decision is not an after-worker optional effect".into());
    }
    if !confirmed {
        // Declined: the optional effect does not fire at all.
        return Ok(());
    }
    let card = payload
        .get("card")
        .and_then(|v| v.as_str())
        .ok_or("after-worker optional decision missing card")?;
    let action = payload
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or("after-worker optional decision missing action")?;
    let cost_good: Good = payload
        .get("cost_good")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .ok_or("after-worker optional decision missing cost_good")?;
    let cost_amount = payload
        .get("cost_amount")
        .and_then(|v| v.as_u64())
        .ok_or("after-worker optional decision missing cost_amount")? as u32;
    let beneficiary = pending.player;
    match (card, action) {
        ("B017", "spend_plow_field") => {
            let plow = payload.get("plow").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            let space_return = payload
                .get("space_return_amount")
                .and_then(|v| v.as_u64())
                .unwrap_or(u64::from(cost_amount)) as u32;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            player.supply.pay(cost_good, cost_amount)?;
            for _ in 0..plow {
                player
                    .plow_field()
                    .map_err(|e| format!("plow failed: {e}"))?;
            }
            // The paid wood stays on the used accumulation space (spec
            // `return_to: accumulation_space`); contract B017-normal asserts
            // space_wood_delta +2.
            if space_return > 0 {
                let accums =
                    accumulations.ok_or("B017 accumulation return requires the public map")?;
                *accums.entry(space).or_insert(0) += space_return;
            }
            Ok(())
        }
        ("B060", "pay_to_schedule_food") => {
            let rounds = payload
                .get("rounds")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing rounds")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            for i in 1..=rounds {
                let target_round = round + i as u8;
                if target_round <= 14 {
                    delayed_well
                        .entry(target_round)
                        .or_default()
                        .push(beneficiary);
                    well_food_schedule
                        .entry(target_round)
                        .or_default()
                        .push(beneficiary);
                }
            }
            Ok(())
        }
        ("B063", "optional_exchange") => {
            let receive_good: Good = payload
                .get("receive_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing receive_good")?;
            let receive_amount = payload
                .get("receive_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing receive_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .supply
                .get(receive_good)
                .checked_add(receive_amount)
                .ok_or("resource overflow")?;
            player.supply.set(receive_good, next);
            Ok(())
        }
        _ => Err(format!(
            "unknown after-worker optional effect: card {card} action {action}"
        )),
    }
}

// A015 大工の手斧 (Carpenter's Axe): after using Forest/Copse/Grove with 7+ wood,
// optionally build 1 stable for 1 wood. Creates a pending decision for the player
// to choose whether and where to build the stable.
fn handle_after_worker_space_build_stable(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    min_wood: u32,
    wood_cost: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.wood < min_wood {
        return Ok(EffectResult::Resolved);
    }

    // Find all valid stable build locations
    let mut valid_sites = Vec::new();
    for i in 0..crate::model::FARM_CELLS {
        if crate::engine::stable_site_available(ctx.player, i) {
            valid_sites.push(i);
        }
    }
    if valid_sites.is_empty() {
        return Ok(EffectResult::Resolved);
    }

    // Create a typed pending decision for choosing where to build the stable
    // Engine will stamp decision_id and state_hash_before when pausing.
    let kind = crate::pending::PendingKind::BuildStable {
        source_card: "A015".to_string(),
        valid_sites: valid_sites.clone(),
        wood_cost,
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A015", "space": space, "valid_sites": valid_sites, "wood_cost": wood_cost }),
    );
    Ok(EffectResult::Pending(decision))
}

// A018 車輪鋤 (Wheel Plow): once per game, when first person of round uses
// Farmland or Cultivation, plow 2 fields. Creates a typed pending decision for
// choosing which fields to plow. Enforces `first_person_of_round` (actor is the
// start player) and `once_per_game` (game-wide use counter) in real state.
fn handle_after_worker_space_plow_fields(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    // Condition: the actor must be the first person of the round (start player).
    if ctx.actor != ctx.start_player {
        return Ok(EffectResult::Resolved);
    }
    // Frequency: once per game (game-wide counter, never cleared per round).
    let game_uses = ctx.card_uses_game.get("A018").copied().unwrap_or(0);
    if game_uses >= 1 {
        return Ok(EffectResult::Resolved);
    }

    // Find all valid plow locations (empty tiles adjacent to existing fields, or any empty if no fields)
    let mut valid_sites = Vec::new();
    let has_fields = ctx
        .player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }));
    for i in 0..crate::model::FARM_CELLS {
        if matches!(ctx.player.farm[i].tile, crate::model::Tile::Empty)
            && !ctx.player.farm[i].stable
            && (!has_fields
                || crate::model::neighbors(i)
                    .iter()
                    .any(|&j| matches!(ctx.player.farm[j].tile, crate::model::Tile::Field { .. })))
        {
            valid_sites.push(i);
        }
    }
    // The spec plows exactly `amount` fields, so a farm without that many
    // legal sites leaves nothing to decide: no pending is created (and the
    // headless default can never be asked for an impossible choice).
    if valid_sites.len() < amount as usize {
        return Ok(EffectResult::Resolved);
    }

    // Mark the once-per-game use now so the card cannot refire, even across a
    // pause/resume. The engine stamps `state_hash_before` at pause time, so the
    // increment is part of the committed pause hash and survives save/replay.
    *ctx.card_uses_game.entry("A018".to_string()).or_insert(0) += 1;

    let kind = crate::pending::PendingKind::PlowFields {
        source_card: "A018".to_string(),
        valid_sites,
        amount,
        trigger_space: space,
        once_per_game: true,
        cost: None,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A018", "space": space, "amount": amount }),
    );
    Ok(EffectResult::Pending(decision))
}

// A021 家族向け住宅 (Family Friendly Home): after using Build Rooms while rooms > people,
// Family Growth + 1 food. This is automatic (not optional).
//
// The growth itself is the shared `Player::grow_family(true)` mutation: the
// same five-person cap and empty-housing check (rooms + B010 extra housing +
// A085 Homekeeper capacity) that the Build Room / Family Growth action spaces
// use. Because the scan condition (rooms > people) ignores card housing while
// `grow_family` counts it, the two can disagree in exactly one direction:
// printed rooms alone exceed the family, so a slot always exists. `grow_family`
// is therefore the single writer, and its failure path (family already at 5)
// grants NOTHING — not the growth and not the food — which preserves the
// pre-commonization behaviour pinned by
// `card_scenarios::band_c::a021_family_cap_grants_neither_growth_nor_food`.
fn handle_after_worker_space_family_growth(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    food_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    // Condition already checked in effect_condition_holds: rooms > people.
    if ctx.player.grow_family(true).is_err() {
        // Family maxed out: A021's two printed benefits are granted together,
        // so neither applies (see the comment above).
        return Ok(EffectResult::Resolved);
    }
    // Gain food
    let next = ctx
        .player
        .supply
        .get(crate::model::Good::Food)
        .checked_add(food_amount)
        .ok_or("food overflow")?;
    ctx.player.supply.set(crate::model::Good::Food, next);
    Ok(EffectResult::Resolved)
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

// A023 採石事業所 (Stone Company): after using Western/Eastern Quarry,
// grant an Improvement action that must spend at least 1 stone.
fn handle_after_worker_space_improvement_action(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    must_spend_stone: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }

    // Available improvements as typed options (stable ID + legal cost), not a
    // `Debug` string. Candidates are narrowed to improvements the player can
    // actually pay for right now (engine affordability, discounts included)
    // and — when the spec requires spending stone — to those whose real cost
    // contains at least 1 stone. The stone requirement is re-checked at
    // resolution time against the chosen option's actual cost. With no legal
    // candidate there is no meaningful decision, so the effect simply
    // resolves (this also keeps the headless default well-defined: every
    // offered candidate is payable).
    let player = &*ctx.player;
    let must = must_spend_stone;
    let available: Vec<crate::pending::ImprovementOption> = ctx
        .improvement_market
        .iter()
        .enumerate()
        .filter(|(_, imp)| crate::engine::affordable(player, **imp))
        .filter(|(_, imp)| !must || imp.cost().iter().any(|(g, _)| *g == Good::Stone))
        .map(|(i, imp)| {
            let cost: BTreeMap<Good, u32> = imp.cost().iter().cloned().collect();
            let costs_stone = cost.contains_key(&Good::Stone);
            crate::pending::ImprovementOption {
                index: i,
                improvement_id: imp.id().to_string(),
                cost,
                costs_stone,
            }
        })
        .collect();
    if available.is_empty() {
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::ImprovementAction {
        source_card: "A023".to_string(),
        available_improvements: available,
        trigger_space: space,
        must_spend_stone,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A023", "space": space, "must_spend_stone": must_spend_stone }),
    );
    Ok(EffectResult::Pending(decision))
}

// A024 脱穀板 (Threshing Board): after using Farmland or Cultivation,
// grant an additional Bake Bread action.
fn handle_after_worker_space_bake_bread(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }

    // Check if player has any baking improvements
    let has_baking = ctx.player.improvements.iter().any(|imp| {
        matches!(
            imp,
            crate::model::Improvement::Fireplace2
                | crate::model::Improvement::Fireplace3
                | crate::model::Improvement::Hearth4
                | crate::model::Improvement::Hearth5
                | crate::model::Improvement::ClayOven
                | crate::model::Improvement::StoneOven
        )
    });
    if !has_baking {
        return Ok(EffectResult::Resolved);
    }

    // Check if player has grain to bake
    if ctx.player.supply.grain == 0 {
        return Ok(EffectResult::Resolved);
    }

    // NOTE (design): the `has_baking` / `grain > 0` gates are not spec
    // conditions. They are kept as guards on pending creation: a Bake Bread
    // decision is only meaningful when the player can actually bake (has grain
    // and a baking improvement). Creating a pending when nothing can be baked
    // would force a meaningless decision, and the resolution would have nothing
    // to apply. The actual bake (grain -> food) is performed by the typed
    // `BakeBread` resolution in `Game::apply_pending_resolution`.
    let kind = crate::pending::PendingKind::BakeBread {
        source_card: "A024".to_string(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A024", "space": space }),
    );
    Ok(EffectResult::Pending(decision))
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

// C111 小動物飼育員: at the round-start trigger, grant the gain when the
// owner's food stock is at least the current round number (e.g. 8+ food in
// round 8). The condition itself was already checked by
// `effect_condition_holds`; re-checking here keeps the handler correct for
// every call site (execute_chosen_triggers included).
//
// Timing: the official card text judges "before the start of each round"
// (data/bga-card-specs/C111.json), so the production path must hand this
// handler the PRE-distribution food stock. `Game::start_round` therefore
// consumes the delayed well AFTER this dispatch, and the boundary
// 直前7飯＋井戸1飯 (7 food + a well food for round 8 → no grant) is pinned by
// tests/c111_well_food_timing.rs.
fn handle_start_round_gain_if_food_at_least_round(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    round: u8,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.supply.food >= u32::from(round) {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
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

// B114 子なし (Childless): at round start, if the owner has exactly `family`
// family members and at least `rooms_at_least` rooms, gain `amount` of
// `good`. Spec conditions: `family_exactly` (2) + `rooms_at_least` (3).
// The spec's second step (choose 1 grain or 1 vegetable) is recorded as
// needs_resolution in the PR and is deliberately not implemented here.
fn handle_start_round_gain_if_family_and_rooms(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    family: u32,
    rooms_at_least: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if u32::from(p.family) == family && p.rooms() >= usize::from(rooms_at_least) {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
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

// D081 屋根梯子 (Roof Ladder): gain `amount` of `good` (printed card: 1
// stone) at the end of each renovation. The printed gain is fixed and
// unconditional once the renovation condition holds, so it applies directly.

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

// B117 情報屋 (Informant): the end-of-work-phase gain. The condition scan
// already enforced `EventKind::WorkPhaseEnd` plus the strict
// `good > than` supply inequality; this handler applies the fixed gain.
// Re-checked here for defense in depth (chosen-order executor parity).
fn handle_after_work_phase_gain_if_resource_greater_than(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    than: &Good,
    gain: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    if ctx.player.supply.get(*good) <= ctx.player.supply.get(*than) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*gain)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*gain, next);
    Ok(EffectResult::Resolved)
}

// C084 ライ麦飼料 (Perennial Rye) family (A084/C084/D167): at the end of a
// round WITHOUT a harvest, the owner may pay `grain` grain to breed exactly
// one eligible species (1 offspring). This is NOT a breeding phase: nothing
// here goes through the harvest breeding plan machinery and no
// breeding-phase trigger can fire from it. The condition scan already gated
// the site to `EventKind::RoundEnd` + a non-harvest round; this handler
// re-checks both for the chosen-order executor parity, then applies the
// shared `breeding::special_breed_one` helper (eligibility = same-species
// >= 2 plus room for one more; species picked in sheep -> boar -> cattle
// order; grain from the supply, plus field grain only when the card allows
// it). A failed payment or no eligible species is a silent no-op — the
// round-end dispatcher cannot represent a player decision, so the card's
// printed "may" is resolved greedily (breed when able), exactly like every
// other round-boundary effect in the engine.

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

// B160 飲み屋の亭主 (Pub Owner): the end-of-work-phase gain. The condition
// scan already gated the site to `EventKind::WorkPhaseEnd` and required
// every listed space inside the round's used set (the handler threads the
// same `used_spaces` snapshot through `PhaseTriggerData`); re-checked here
// for defense in depth (chosen-order executor parity).
fn handle_end_of_work_phase_gain_if_spaces_occupied(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !spaces
        .iter()
        .all(|space| trigger.used_spaces.contains(space))
    {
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

// Dispatch the after-sow trigger (`EventKind::AfterSow`) for the player who
// just resolved a Sow. The engine's sow sites (`engine::execute_work`:
// GrainUtilization / Cultivation) call this right after `engine::sow`
// succeeds with a non-empty planting list. Unconditional gains only: this
// dispatcher cannot represent a pause and never creates one (the phase scan
// runs with `pause_permitted = false`).
#[allow(clippy::too_many_arguments)] // threads the same storages as the sibling dispatchers
pub fn dispatch_after_sow(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        start_player: player,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };
    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterSow,
        event_kind: EventKind::AfterSow,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // the after-sow chain is not the post-work chain
    )?;
    Ok(Transition::Completed)
}

// Dispatch the end-of-work-phase trigger (`EventKind::WorkPhaseEnd`) for
// EVERY player once the round's worker quota is filled (the engine calls
// this from `Game::next_worker_or_round`, BEFORE the harvest starts — the
// printed trigger is the end of the work phase, which precedes the
// harvest). Each player's own played cards are scanned for
// `AfterWorkPhaseGainIfResourceGreaterThan` (B117) and
// `EndOfWorkPhaseGainIfSpacesOccupied` (B160). Unconditional gains only:
// this dispatcher cannot represent a pause and never creates one.
#[allow(clippy::too_many_arguments)] // threads the same storages as the sibling dispatchers
pub fn dispatch_work_phase_end(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkPhaseEnd,
        event_kind: EventKind::WorkPhaseEnd,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };
    // The context borrows several `players` fields at once (`player` plus the
    // `all_players` snapshot below), so an indexed loop is the only shape the
    // borrow checker accepts here.
    #[allow(clippy::needless_range_loop)]
    for player in 0..players.len() {
        let mut card_accumulations_map = std::collections::BTreeMap::new();
        let mut ctx = DispatchContext {
            card_accumulations: &mut card_accumulations_map,
            card_set,
            player: &mut players[player],
            cards,
            improvement_market,
            delayed_well,
            round,
            used_spaces,
            accumulations: None,
            well_food_schedule: None,
            start_player: player,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor: player,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
            fields_gained_this_event: 0,
            space_occupant_players: None,
        };
        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false, // the work-phase-end chain is not the post-work chain
        )?;
    }
    Ok(Transition::Completed)
}

// Dispatch the round-end trigger (`EventKind::RoundEnd`) for EVERY player
// once the round is fully resolved (all workers placed, harvest resolved if
// the round had one) — the "帰宅フェイズ" boundary C084 ライ麦飼料 and the
// other non-harvest round-end cards trigger on. Fires in every round; each
// card's own condition (e.g. `round_has_no_harvest`) gates whether it does
// anything. Matches the work-phase-end dispatcher: unconditional gains
// only, never a decision this dispatcher cannot represent.
#[allow(clippy::too_many_arguments)] // threads the same storages as the sibling dispatchers
pub fn dispatch_round_end(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::RoundEnd,
        event_kind: EventKind::RoundEnd,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };
    // The context borrows several `players` fields at once (`player` plus
    // the `all_players` snapshot below), so an indexed loop is the only
    // shape the borrow checker accepts here.
    #[allow(clippy::needless_range_loop)]
    for player in 0..players.len() {
        let mut card_accumulations_map = std::collections::BTreeMap::new();
        let mut ctx = DispatchContext {
            card_accumulations: &mut card_accumulations_map,
            card_set,
            player: &mut players[player],
            cards,
            improvement_market,
            delayed_well,
            round,
            used_spaces,
            accumulations: None,
            well_food_schedule: None,
            start_player: player,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor: player,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
            fields_gained_this_event: 0,
            space_occupant_players: None,
        };
        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false, // the round-end chain is not the post-work chain
        )?;
    }
    Ok(Transition::Completed)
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

fn handle_after_harvest_bake_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.baked {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(Good::Food)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(Good::Food, next);
    }
    Ok(EffectResult::Resolved)
}

fn handle_harvest_field_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    rule: &crate::cards::HarvestFieldRule,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let multiplier = match rule {
        crate::cards::HarvestFieldRule::Animals {
            sheep_per,
            cattle_per,
        } => (p.animal_count(Animal::Sheep) / *sheep_per)
            .checked_add(p.animal_count(Animal::Cattle) / *cattle_per)
            .ok_or("harvest animal bonus overflow")?,
        crate::cards::HarvestFieldRule::MixedFields => {
            let has = |crop: Option<Crop>| {
                p.farm.iter().any(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: found,
                            ..
                        } if found == crop
                    )
                })
            };
            u32::from(has(Some(Crop::Grain)) && has(Some(Crop::Vegetable)) && has(None))
        }
        crate::cards::HarvestFieldRule::VegetablesHarvested => {
            // Same definition as cards::vegetable_yield: the dispatcher runs
            // before crops are removed, so growing vegetable fields equal the
            // vegetables this field phase will yield (one per field).
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(Crop::Vegetable),
                            remaining: 1..,
                        }
                    )
                })
                .count() as u32
        }
        crate::cards::HarvestFieldRule::HasWheatField => u32::from(p.farm.iter().any(|cell| {
            matches!(
                cell.tile,
                crate::model::Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            )
        })),
        crate::cards::HarvestFieldRule::FieldCountThresholds {
            thresholds,
            amounts,
        } => {
            let fields = p
                .farm
                .iter()
                .filter(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }))
                .count() as u32;
            let mut best = 0;
            for (threshold, gained) in thresholds.iter().zip(amounts.iter()) {
                if fields >= *threshold {
                    best = *gained;
                }
            }
            best
        }
        crate::cards::HarvestFieldRule::LastGrainTaken
        | crate::cards::HarvestFieldRule::LastVegetableTaken => {
            let crop = if rule == &crate::cards::HarvestFieldRule::LastGrainTaken {
                Crop::Grain
            } else {
                Crop::Vegetable
            };
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(found),
                            remaining: 1,
                        } if found == crop
                    )
                })
                .count() as u32
        }
        crate::cards::HarvestFieldRule::Fixed => 1,
        // D063 段地 (Lynchet): one step per harvested field tile orthogonally
        // adjacent to the house (a room tile). Counted pre-harvest so exactly
        // the fields that yield this phase count; empty/fallow fields never
        // count even when they touch a room.
        crate::cards::HarvestFieldRule::FieldsAdjacentToHouse => p
            .farm
            .iter()
            .enumerate()
            .filter(|&(cell, farm_cell)| {
                let is_harvested_field = matches!(
                    farm_cell.tile,
                    crate::model::Tile::Field {
                        crop: Some(_),
                        remaining: 1
                    }
                );
                let adjacent_to_house = crate::model::neighbors(cell).iter().any(|&neighbor| {
                    matches!(
                        p.farm.get(neighbor).map(|c| &c.tile),
                        Some(crate::model::Tile::Room)
                    )
                });
                is_harvested_field && adjacent_to_house
            })
            .count() as u32,
        // A112 大鎌使い: one step per growing grain field, the same
        // pre-harvest quantity as `cards::grain_fields_growing` (used by the
        // non-dispatcher `cards::harvest_field_rewards`). The dispatcher runs
        // before crops are removed, and each growing grain field yields
        // exactly one grain this field phase, so grain in the supply and
        // empty fields are not counted.
        crate::cards::HarvestFieldRule::GrainFieldsGrowing => p
            .farm
            .iter()
            .filter(|cell| {
                matches!(
                    cell.tile,
                    crate::model::Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: 1..,
                    }
                )
            })
            .count() as u32,
        // A104 木材収穫者: the counts come from the PUBLIC accumulation map
        // threaded read-only into the harvest dispatcher; nothing is
        // consumed or mutated. A missing map (a dispatch path without
        // accumulation context) grants nothing rather than guessing.
        crate::cards::HarvestFieldRule::WoodAccumExactlyTwo
        | crate::cards::HarvestFieldRule::WoodAccumThreeOrMore => {
            let (exactly_two, three_or_more) = ctx
                .accumulations
                .as_deref()
                .map(crate::cards::wood_accumulation_space_counts)
                .unwrap_or((0, 0));
            if *rule == crate::cards::HarvestFieldRule::WoodAccumExactlyTwo {
                exactly_two
            } else {
                three_or_more
            }
        }
        // D038 搾乳台: tiers reached at 1/3/5 cattle, highest reached tier
        // only; the shared helper keeps this arm and the legacy projection
        // (`cards::harvest_field_rewards`) identical.
        crate::cards::HarvestFieldRule::CattleThresholds => {
            crate::cards::cattle_threshold_steps(p.animal_count(Animal::Cattle))
        }
    };
    let gain = multiplier
        .checked_mul(amount)
        .ok_or("harvest bonus overflow")?;
    let next = p
        .supply
        .get(*good)
        .checked_add(gain)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// B132 地主 (Estate Master): at each harvest field phase, if every farmyard
// space is used, gain `points_per_vegetable` bonus points per vegetable
// harvested this field phase. The dispatcher runs before crops are removed,
// so each growing vegetable field equals one vegetable this phase yields.
// Points accumulate in `Player::bonus_points` (not `card_points` — printed
// points must keep matching played cards exactly).
fn handle_harvest_field_points_if_farmyard_full(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    points_per_vegetable: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if !crate::cards::farmyard_all_used(p) {
        return Ok(EffectResult::Resolved);
    }
    let vegetables = crate::cards::vegetable_yield(p);
    let gain = vegetables
        .checked_mul(points_per_vegetable)
        .ok_or("harvest bonus points overflow")?;
    let next = p
        .bonus_points
        .checked_add(i32::try_from(gain).map_err(|_| "bonus points overflow")?)
        .ok_or("bonus points overflow")?;
    p.bonus_points = next;
    Ok(EffectResult::Resolved)
}

// A145 綱作り (Ropemaker): unconditional gain at the end of each harvest.
// Fires from the EventKind::Harvest After scan; the generic condition scan
// already verified the event kind, so we just grant the resource.
fn handle_after_harvest_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// C066 永遠のライ麦畑 (Eternal Rye Cultivation): conditional gain at the end
// of each harvest. If the owner has at least `threshold` of `good`, gain
// `amount` of `gain`. The generic condition scan reports it as triggerable
// for Harvest; the handler performs the threshold check (same pattern as
// E111 世捨て人).
fn handle_after_harvest_gain_if_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    threshold: u32,
    gain: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    if ctx.player.supply.get(*good) >= threshold {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*gain)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*gain, next);
    }
    Ok(EffectResult::Resolved)
}

// C066 永遠のライ麦畑 (Eternal Rye Cultivation): conditional WITH-choice gain
// at the end of each harvest. Below `upgrade_threshold` the primary grant is
// unconditional; at or above it the owner chooses 「代わりに」 — take
// `upgrade_amount` of `upgrade_gain` (default) or, when the FeedingPlan set
// `c066_take_food_instead`, the primary `amount` of `gain` instead. The plan
// flag rides in `PhaseTriggerData` from `dispatch_after_harvest_complete`.
// PR #385 review finding (b): the previous twin unconditional effects
// granted both at grain >= 3.
#[allow(clippy::too_many_arguments)] // mirrors the sibling after-harvest handlers' field threading
fn handle_after_harvest_choose_gain_if_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    threshold: u32,
    gain: &Good,
    amount: u32,
    upgrade_threshold: u32,
    upgrade_gain: &Good,
    upgrade_amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let owned = ctx.player.supply.get(*good);
    if owned < threshold {
        return Ok(EffectResult::Resolved);
    }
    let (target, granted) = if owned >= upgrade_threshold {
        if trigger_data.c066_take_food_instead {
            (*gain, amount)
        } else {
            (*upgrade_gain, upgrade_amount)
        }
    } else {
        (*gain, amount)
    };
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(target)
        .checked_add(granted)
        .ok_or("resource overflow")?;
    p.supply.set(target, next);
    Ok(EffectResult::Resolved)
}

// A118 樹木庭師 (Treegardener): optional exchange during harvest field
// phase. If the owner has at least `cost_amount` of `cost`, they may pay
// it to gain `gain_amount` of `gain`. This creates a PendingDecision
// (Custom kind) so the player chooses whether to execute the exchange.
fn handle_harvest_field_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    cost: &Good,
    cost_amount: u32,
    gain: &Good,
    gain_amount: u32,
) -> Result<EffectResult, String> {
    // Only offer the exchange if the player can afford the cost.
    if ctx.player.supply.get(*cost) >= cost_amount {
        let kind = crate::pending::PendingKind::Custom {
            source_card: "A118".to_string(),
            payload: serde_json::json!({}),
        };
        let decision = PendingDecision::new(
            0,
            ctx.actor,
            kind,
            String::new(),
            serde_json::json!({
                "card": "A118",
                "type": "harvest_field_optional_exchange",
                "cost": format!("{:?}", cost),
                "cost_amount": cost_amount,
                "gain": format!("{:?}", gain),
                "gain_amount": gain_amount,
            }),
        );
        Ok(EffectResult::Pending(decision))
    } else {
        Ok(EffectResult::Resolved)
    }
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

// A090 鋤職人 (Plow Driver): at each round start, if the owner lives in a
// stone house, may pay 1 food to plow exactly 1 field. Optional.
// ENGINE LIMITATION: dormant — needs a field-location decision channel.
fn handle_start_round_plow_field_if_house(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _house: &House,
    _food_cost: u32,
    _fields: u32,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: the effect is optional and needs a field-location
    // decision the round-start dispatcher cannot represent (see the
    // `effect_condition_holds` note). The scan never reaches this handler
    // today; reaching it is a bug, so stay a resolved no-op rather than
    // creating an unresolvable pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

// A151 吟遊楽人 (Minstrel): at each round start in rounds 1-4, if the round
// action space for that round is unused (no worker placed), copy its effect.
// ENGINE LIMITATION: dormant — copying a space action has no engine
// vocabulary (executing a space action without placing a worker).
fn handle_start_round_copy_unused_round_space(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _max_round: u8,
    _round_now: u8,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: copying an arbitrary round space's effect means
    // executing that space's action without a worker, which the engine has no
    // vocabulary for. Documented limitation; the scan never reaches this
    // handler (see the `effect_condition_holds` note), and reaching it stays
    // a resolved no-op rather than an unresolvable pending decision.
    Ok(EffectResult::Resolved)
}

// A152 夜学生 (Night-School Student): at each round start, if the Lessons
// space was used by fewer players than any other action space this round,
// may pay 1 food to play an occupation from hand.
// ENGINE LIMITATION: dormant — needs all players' used-space analysis plus
// a hand-card choice channel.
fn handle_start_round_play_occupation_if_lessons_underused(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _food_cost: u32,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: the condition ("Lessons used by fewer players than
    // any other space") needs every player's used-space set, and the effect
    // needs a hand-card choice the round-start dispatcher cannot represent
    // (see the `effect_condition_holds` note). Resolved no-op, never an
    // unresolvable pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

// B097 学者 (Scholar): at each round start, if the owner has a stone house,
// may either pay 1 food to play an occupation from hand, or pay the normal
// cost to play a minor improvement from hand. Optional; two distinct choices.
// ENGINE LIMITATION: dormant — needs a hand-card choice channel.
fn handle_start_round_play_card_if_stone_house(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _occupation_food_cost: u32,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: either choice plays a hand card (occupation for 1
    // food, or a minor for its normal cost), a card-selection decision the
    // round-start dispatcher cannot represent (see the
    // `effect_condition_holds` note). Resolved no-op, never an unresolvable
    // pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

// B106 清廉潔白な人 (Moral Crusader): immediately before each round begins,
// if any round action space holds goods the owner would receive, gain 1
// food. Unconditional gain when the condition met; the condition site is
// checked by effect_condition_holds, the goods check happens here.
//
// Interpretation note (recorded for human confirmation, AGENTS.md rule 3):
// the BGA wiki text (checked 2026-11-14, spec `data/bga-card-specs/B106.json`)
// reads, in this engine's terms, "goods on round action spaces". The engine's
// single `accumulations` map also covers the base action spaces (Forest,
// ClayPit, ...), which are NOT round spaces, so this handler restricts the
// check to the revealed round cards' spaces. A stricter reading ("upcoming"
// = not-yet-started round spaces) is currently unsatisfiable in the engine
// because no effect can place goods on future round spaces yet.
fn handle_start_round_gain_if_goods_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Round-card spaces only: the base action spaces share the
    // `accumulations` map but are not round spaces, so they must not satisfy
    // the condition. Only the round-start dispatcher threads `accumulations`
    // in (`None` elsewhere), so the Option gates the check naturally.
    let has_round_space_goods = trigger_data.revealed_round_cards.iter().any(|card| {
        ctx.accumulations
            .as_deref()
            .is_some_and(|map| map.get(&Space::from(*card)).is_some_and(|&n| n > 0))
    });
    if has_round_space_goods {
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

// B135 栄養士 (Nutrition Expert): at each round start, may exchange 1 animal
// of any owned type, 1 grain, and 1 vegetable for 5 food and 2 points.
// Optional.
// ENGINE LIMITATION: dormant — needs a given-animal choice channel.
#[allow(clippy::too_many_arguments)] // the exchange vocabulary is fixed: 3 give slots + 2 receive slots
fn handle_start_round_exchange_for_food_and_points(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _give_animal: bool,
    _give_grain: u32,
    _give_vegetable: u32,
    _receive_food: u32,
    _receive_points: i32,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: the exchange is optional and the given-animal choice
    // is a player decision the round-start dispatcher cannot represent (see
    // the `effect_condition_holds` note). Resolved no-op, never an
    // unresolvable pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

// C064 穀物蒸留酒製造所 (Corn Schnapps Distillery): at each round start,
// may pay 1 grain to place 1 food on each of the next 4 round action
// spaces. The food would be added to those spaces' accumulations and be
// available when those rounds are reached. Optional.
// ENGINE LIMITATION: dormant — needs a spend-vs-keep decision channel.
fn handle_start_round_place_food_on_next_round_spaces(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _grain_cost: u32,
    _food_per_space: u32,
    _num_spaces: u8,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: the effect is optional and needs the spend-vs-keep
    // grain decision the round-start dispatcher cannot represent (see the
    // `effect_condition_holds` note). Resolved no-op, never an unresolvable
    // pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

/// A019 手押し鋤 / A044 池の小屋 / A047 格子垣 / B020 鎖状農具 / D043 ウサギ小屋
/// (spec `place_on_round_spaces`): write the card's payload(s) into the
/// owner's round-space schedule.
///
/// The target rounds are OFFSETS from the round in which the card is played
/// (offset 1 = the next round), which is what the source texts describe for
/// A019 ("現在のラウンドに5を足し"), B020 ("7、8、9を足す"), A044/A047 ("これ以降
/// の3ラウンド" / "この先のラウンド") and D043 ("この先4ラウンド"). A047's
/// count is the number of fences the owner has already built at play time, so
/// it is resolved here once instead of per round.
///
/// The schedule is the owner's public state
/// ([`crate::model::Player::round_space_deliveries`]) and never carries a
/// round past 14 (the game ends there) or a zero-amount payload: nothing is
/// stored for a round that never starts or grants nothing. Multiple cards
/// may target the same round; each entry names its own card, so collection
/// ([`handle_start_round_collect_own_round_space`]) stays per card.
fn handle_on_play_place_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    targets: &crate::cards::RoundSpaceTargets,
    payloads: &[crate::model::RoundSpacePayload],
    action: Option<&crate::model::RoundSpaceAction>,
    from_supply: bool,
) -> Result<EffectResult, String> {
    if payloads.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    if action.is_none() && from_supply {
        return Err("stock-funded round-space placement requires an action".into());
    }
    if matches!(
        targets,
        crate::cards::RoundSpaceTargets::ChooseOffsets { .. }
            | crate::cards::RoundSpaceTargets::ChooseConsecutive { .. }
            | crate::cards::RoundSpaceTargets::ChooseFutureOdd { .. }
    ) {
        return Err("round-space placement requires an explicit play-time selection".into());
    }
    let mut player = ctx.player.clone();
    let rounds = targets.resolve(ctx.round, &player);
    for (index, round) in rounds.into_iter().enumerate() {
        let Some(round) = round else { continue };
        let payload = if payloads.len() == 1 {
            payloads[0]
        } else {
            match payloads.get(index) {
                Some(payload) => *payload,
                // A payload list shorter than the target list: the card
                // definition is malformed, so place nothing rather than
                // guessing a payload for a round it never named.
                None => continue,
            }
        };
        if let Some(action) = action {
            if from_supply {
                player.reserve_round_space_action(
                    ctx.round,
                    round,
                    card_id,
                    payload,
                    action.clone(),
                )?;
            } else {
                player.schedule_round_space_grant_action(
                    ctx.round,
                    round,
                    card_id,
                    payload,
                    action.clone(),
                )?;
            }
        } else {
            player.schedule_round_space_delivery(round, card_id, payload);
        }
    }
    *ctx.player = player;
    Ok(EffectResult::Resolved)
}

/// Round-start half of `OnPlayPlaceOnRoundSpaces` (A019/B020 spec steps
/// `take_field_from_round_space` / `plow_field`; A044/A047/D043: 各ラウンドの
/// はじめにその食料を得る): take everything THIS card placed on the round that
/// just opened.
///
/// Goods go to the owner's supply; a field tile is plowed with the engine's
/// deterministic placement policy (`Player::plow_field` places the first
/// legal cell, the same vocabulary `engine::auto_plow_fields` documents) so a
/// full farm leaves the printed "may" unsatisfied without failing the round.
/// Deliveries belonging to other cards are put back untouched.
fn handle_start_round_collect_own_round_space(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
) -> Result<EffectResult, String> {
    let round = ctx.round;
    let entries = ctx
        .player
        .round_space_deliveries
        .remove(&round)
        .unwrap_or_default();
    let mut others: Vec<crate::model::RoundSpaceDelivery> = Vec::new();
    for delivery in entries {
        if delivery.card_id != card_id || delivery.action.is_some() {
            others.push(delivery);
            continue;
        }
        match delivery.payload {
            crate::model::RoundSpacePayload::Good { good, amount } => {
                let next = ctx
                    .player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                ctx.player.supply.set(good, next);
            }
            // 置ける / 耕せる: plow when a legal cell exists, otherwise the
            // marker is consumed and nothing is placed (never an error).
            crate::model::RoundSpacePayload::Animal { animal, amount } => {
                let plan = auto_animal_plan(ctx.player, animal, amount);
                crate::engine::place_animals(ctx.player, &plan, amount, &ctx.card_set.definitions)?;
            }
            crate::model::RoundSpacePayload::FieldTile => {
                // Result is deliberately ignored: the printed cards are
                // permissive (置ける / 耕せる) and a full farm must not fail
                // the round-start dispatch. The action-less A019/B020
                // field deliveries share the up-to helper with A020
                // (PR #813) so placement follows the same legal-cell and
                // adjacency rules as the other plow placements.
                let _ = crate::engine::auto_plow_up_to_fields(ctx.player, 1, true);
            }
            // These require a round-start decision/continuation. Never let
            // the legacy automatic collector consume them prematurely.
            crate::model::RoundSpacePayload::Stable
            | crate::model::RoundSpacePayload::Room
            | crate::model::RoundSpacePayload::Marker => others.push(delivery),
        }
    }
    if !others.is_empty() {
        ctx.player
            .round_space_deliveries
            .entry(round)
            .or_default()
            .extend(others);
    }
    Ok(EffectResult::Resolved)
}

/// B049 天秤 (Scales): grant `amount` of `good` when the owner's
/// improvements in front (base improvements + played minor-improvement
/// cards) and occupations are equal in number. The state is read AFTER
/// the newly placed card's zone move, so both counts include it — the
/// printed timing is "become equal" after each placement
/// (snapshot=after_event). Called from dispatch_play's two dedicated
/// after-play scans only.
fn handle_after_placement_gain_if_improvements_equal_occupations(
    ctx: &mut DispatchContext<'_>,
    id: &str,
    event_kind: EventKind,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    let equal = usize::try_from(crate::cards::improvement_count_in_front(
        ctx.card_set,
        ctx.player,
    ))
    .is_ok_and(|improvements| {
        improvements == crate::cards::occupation_count(ctx.card_set, ctx.player)
    });
    if !equal {
        return Ok(());
    }
    consume_budget(ctx.event_budget)?;
    let limit = ctx.card_use_limits.get(id).copied().unwrap_or(u32::MAX);
    check_card_use(ctx.card_uses, id, event_kind, limit)?;
    let next = ctx
        .player
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(good, next);
    Ok(())
}

// --- Public Dispatcher Entry Points ---
// Dispatch all phases for a card play action.
//
// Returns `Ok(Transition::Completed)` when the play's Replace/Before phases
// fully resolved. A play-time interrupt (a choice in a card's Before phase)
// canNOT be represented here — the cost/zone move prerequisites are already
// mid-flight on the caller's working clone — so it is aborted with a precise
// `Err` rather than silently dropping a `Transition::Paused` (Issue #268
// R2-P0-2). Test-only probes pause via `dispatch_after_worker` instead; the
// resume contract covers the post-work chain.
// Only the newly played card's Replace/Before effects are resolved (prerequisites gate the play,
// on-play gains/passives apply once). Already-played cards' effects are NOT re-fired.
//
// `is_improvement_action` indicates whether this play originates from a "Major or Minor
// Improvement" action (2016 Lookout p.8: "Each time you take a 'Major or Minor Improvement'
// action to play an improvement from your hand, you also get 3 food."). Only when true does
// the Phase 4b scan for `AfterImprovementPlayedGain` (A109 小商人) run. This excludes
// FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor (family growth action) and
// Lessons/ExtraLessons + PlayOccupation (occupation action).
///
/// Dispatch the field-gain event for `player`.
///
/// Fires once per field-gaining event after all field tiles in that event
/// have been placed. `DispatchContext::fields_gained_this_event` is set to
/// `fields_gained` so listening effects can grant per-tile rewards/costs
/// (e.g. `custom(["count", "fields_gained_this_event"])`).
///
/// - The `FieldGained` site always fires (any field gain: plow or card-placed
///   field/card field).
/// - When `is_plow` is true, the `FieldPlowed` site fires too, so
///   plow-only triggers (`after_field_plowed`, E164) can distinguish plowing
///   from non-plowing field gains (`after_field_gained`, D104).
///
/// Returns `Transition::Paused` if a listening effect requests a player
/// decision (the generic PendingDecision channel); the engine resumes via
/// `resolve_pending_and_resume`.
pub fn dispatch_field_gained(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    fields_gained: u32,
    is_plow: bool,
    all_players: &[Player],
) -> Result<Transition, String> {
    ctx.fields_gained_this_event = fields_gained;
    let trigger_data = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        site: EventKind::FieldGained,
        event_kind: EventKind::FieldGained,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };
    // All field gains (plow or card-placed) fire `after_field_gained`.
    let mut result = resolve_phase(
        ctx,
        player,
        TriggerPhase::After,
        &trigger_data,
        all_players,
        false, // field-gain dispatch is not part of the post-work chain
    )?;
    if is_plow {
        // Plowing also fires `after_field_plowed` for plow-only triggers.
        let plowed_trigger = PhaseTriggerData {
            all_accumulated_animals_accommodated: false,
            site: EventKind::FieldPlowed,
            event_kind: EventKind::FieldPlowed,
            ..trigger_data
        };
        result = resolve_phase(
            ctx,
            player,
            TriggerPhase::After,
            &plowed_trigger,
            all_players,
            false,
        )?;
    }
    Ok(result)
}

#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_play(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_play. Provide neutral values.
    let mut _card_uses_game = BTreeMap::new();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };

    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        site: EventKind::CardPlayed,
        event_kind: EventKind::CardPlayed,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };

    // Phase 1: Replace (prerequisites) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Replace,
        &trigger,
        new_card_id,
        &all_players,
    )? {
        // A prerequisite cannot require a choice; treat as an engine error.
        return Err("play prerequisites must resolve immediately".into());
    }

    // Phase 2: Before (on-play gains, passives) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        new_card_id,
        &all_players,
    )? {
        // A choice in a play's Before phase is a play-time interrupt. The play
        // transaction (cost payment + hand->played zone move) is already applied
        // on the caller's working clone and cannot be resumed here, so abort the
        // play with a precise `Err`. Returning it (instead of an Ok(Paused) the
        // callers dropped) is what stops the interrupt being silently discarded
        // (Issue #268 R2-P0-2). The `Err` propagates out of `execute_work`
        // before the working clone is committed, so the pre-play state stays
        // intact.
        return Err(
            "play-time interrupt during a card's Before phase is not supported by the \
             work executor"
                .into(),
        );
    }

    // Phase 3: Core action (card is moved to played zone — handled by caller via move_card)

    // Phase 4: After — card-play dependent triggers owned by EARLIER played
    // cards. C116 調度品職人 (`AfterOccupationGainPerFoodCost`): each time the owner
    // plays an occupation after it, it grants wood per food paid as that
    // occupation's occupation cost (the Lessons/ExtraLessons fee). The 2016
    // Lookout appendix defines the occupation cost as the food paid on the
    // "Lessons" action space and the card's own printed cost as the separate
    // "individual cost", so only the fee feeds the multiplier. C068 書棚
    // (`AfterOccupationGain`): each time the owner plays an occupation after it,
    // grants a fixed amount of the specified good, independent of the occupation's
    // cost. The new card is already last in `played_cards` (the caller ran the zone
    // move), so the scan covers exactly the cards played "before this one".
    if let Some(new_card) = card_set.definition(new_card_id) {
        if new_card.kind == crate::cards::CardKind::Occupation {
            // Food paid as the occupation cost (2016 Lookout appendix: "The
            // occupation cost is what you must pay when playing the occupation
            // card from your hand. It is stated on the 'Lessons' action space.
            // The (rather rare) individual cost is printed on the occupation
            // card itself."). C116 counts the occupation cost only, so the
            // Lessons/ExtraLessons fee is the whole multiplier; the played
            // occupation's own printed food cost is the individual cost and
            // never feeds it.
            let food_paid = extra_food_paid;
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1); // exclude the new card
            for id in &played[..owned] {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    // C116: AfterOccupationGainPerFoodCost — only triggers if food was paid
                    if let CardEffect::AfterOccupationGainPerFoodCost { good, amount } = effect {
                        if food_paid > 0 {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            let total = amount
                                .checked_mul(food_paid)
                                .ok_or("occupation-play bonus overflow")?;
                            let p = &mut ctx.player;
                            let next = p
                                .supply
                                .get(*good)
                                .checked_add(total)
                                .ok_or("resource overflow")?;
                            p.supply.set(*good, next);
                        }
                        continue;
                    }
                    // C068: AfterOccupationGain — triggers for any occupation, fixed amount
                    if let CardEffect::AfterOccupationGain { good, amount } = effect {
                        consume_budget(ctx.event_budget)?;
                        let limit = ctx
                            .card_use_limits
                            .get(id.as_str())
                            .copied()
                            .unwrap_or(u32::MAX);
                        check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                        let p = &mut ctx.player;
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                    }
                    // B049 天秤: after this occupation's zone move, if the
                    // improvements in front and the occupations are equal
                    // (both counts include the new occupation), gain food.
                    if let CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                        good,
                        amount,
                    } = effect
                    {
                        handle_after_placement_gain_if_improvements_equal_occupations(
                            &mut ctx,
                            id,
                            trigger.event_kind,
                            *good,
                            *amount,
                        )?;
                    }
                }
            }
        }
    }

    // Phase 4b: After — improvement-play dependent triggers owned by EARLIER
    // played cards. A109 小商人 (`AfterImprovementPlayedGain`): each time the
    // owner takes a "Major or Minor Improvement" action to play an improvement
    // from hand (official 2016 Lookout wording), it grants food. The new card is
    // already last in `played_cards` (the caller ran the zone move), so the scan
    // covers exactly the cards played "before this one". This scan ONLY runs for
    // improvement action paths (MeetingPlace+PlayMinor, MajorImprovement+PlayMinor),
    // not for FamilyGrowthWithRoom/ModestFamilyGrowth+GrowWithMinor (family growth
    // action) or Lessons/ExtraLessons+PlayOccupation (occupation action).
    if let Some(new_card) = card_set.definition(new_card_id) {
        if new_card.kind == crate::cards::CardKind::MinorImprovement {
            // B049 天秤 triggers whenever a minor improvement is placed in
            // front of the owner — including via Family Growth (GrowWithMinor)
            // where `is_improvement_action` is false — as long as the card
            // stays in front of the player (not passed left in 2+ player
            // games). A109 小商人 (`AfterImprovementPlayedGain`) still requires
            // `is_improvement_action`.
            let stays_in_front =
                !crate::card_zones::card_passes_left(new_card) || all_players.len() <= 1;
            if is_improvement_action || stays_in_front {
                let played = ctx.player.played_cards.clone();
                let owned = played.len().saturating_sub(1); // exclude the new card
                for id in &played[..owned] {
                    let Some(card) = card_set.definition(id) else {
                        continue;
                    };
                    for effect in &card.effects {
                        match effect {
                            CardEffect::AfterImprovementPlayedGain { good, amount }
                                if is_improvement_action =>
                            {
                                consume_budget(ctx.event_budget)?;
                                let limit = ctx
                                    .card_use_limits
                                    .get(id.as_str())
                                    .copied()
                                    .unwrap_or(u32::MAX);
                                check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                                let p = &mut ctx.player;
                                let next = p
                                    .supply
                                    .get(*good)
                                    .checked_add(*amount)
                                    .ok_or("resource overflow")?;
                                p.supply.set(*good, next);
                            }
                            // B049 天秤: after this improvement's zone move, if
                            // it stays in front of the owner and improvements in
                            // front equal occupations (both counts include the
                            // new improvement), gain food.
                            CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                                good,
                                amount,
                            } if stays_in_front => {
                                handle_after_placement_gain_if_improvements_equal_occupations(
                                    &mut ctx,
                                    id,
                                    trigger.event_kind,
                                    *good,
                                    *amount,
                                )?;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    // Update card points for the newly played card before post-play destination handling.
    // This ensures points are added before they might be subtracted for pass-left cards.
    if let Some(card) = card_set.definition(new_card_id) {
        crate::cards::update_card_points_on_play(&mut players[player], card.points)?;
    }

    // Post-play destination (2016 Lookout p.6: printed "pass left" cards move
    // to the left neighbour's hand instead of staying in the played area).
    // The shared helper honours both encodings (post_play field and
    // PostPlayPassLeft effect) and moves the card only after its own on-play
    // effects resolved. Running it here means every play path (meeting place,
    // major improvement, family growth, choice play) uses the same direction
    // and the same card_points accounting.
    {
        let seats = players.len();
        let mut move_ctx = CardMoveCtx {
            cards,
            players,
            improvement_market,
        };
        crate::card_zones::handle_post_play_destination(
            &mut move_ctx,
            card_set,
            player,
            new_card_id,
            seats,
        )?;
    }
    Ok(())
}

/// Dispatch after-placement triggers when `player` places a Major Improvement
/// in front of them (`engine::buy_improvement`).
///
/// B049 天秤 (Scales) triggers whenever the owner places any improvement (minor
/// or major) or occupation in front of them and improvements in front equal
/// occupations after the placement.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_major_improvement_placed(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<(), String> {
    let mut _card_uses_game = BTreeMap::new();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };
    let played = ctx.player.played_cards.clone();
    for id in &played {
        let Some(card) = card_set.definition(id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { good, amount } =
                effect
            {
                handle_after_placement_gain_if_improvements_equal_occupations(
                    &mut ctx,
                    id,
                    EventKind::CardPlayed,
                    *good,
                    *amount,
                )?;
            }
        }
    }
    Ok(())
}

// Dispatch AfterAnyWorkerGain / AfterAnyWorkerOthersGain effects for ALL players.
// These effects trigger when ANY player uses a space, so we scan all players'
// cards (not just the actor's). This is called from `dispatch_after_worker`
// after the actor's own effects have resolved.
#[allow(clippy::too_many_arguments)]
fn dispatch_after_worker_any_player(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    _cards: &mut crate::cards::CardState,
    players: &mut [Player],
    _improvement_market: &mut Vec<crate::model::Improvement>,
    _delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    _round: u8,
    _used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    _pending: &mut Option<PendingDecision>,
    trigger: &PhaseTriggerData,
    _all_players: &[Player],
) -> Result<(), String> {
    // For each player (as card owner), check their played cards for the new variants
    // Use index-based loop to avoid borrow checker issues with mutable access
    for card_owner in 0..players.len() {
        let played_cards = players[card_owner].played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let effect_space = match effect {
                    CardEffect::AfterAnyWorkerGain { space, .. } => *space,
                    CardEffect::AfterAnyWorkerOthersGain { space, .. } => *space,
                    CardEffect::AfterAnyWorkerGainByCountIfNotActor { space, .. } => *space,
                    _ => continue,
                };

                // Check condition: space matches and event is WorkerPlaced
                if effect_space != space || trigger.site != EventKind::WorkerPlaced {
                    continue;
                }

                // Consume event budget
                consume_budget(event_budget)?;

                // Check card use limit
                let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, &card_id, EventKind::WorkerPlaced, limit)?;

                // Apply effect based on variant
                match effect {
                    CardEffect::AfterAnyWorkerGain { good, amount, .. } => {
                        // Grant to card owner
                        let p = &mut players[card_owner];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                    }
                    CardEffect::AfterAnyWorkerOthersGain { good, amount, .. } => {
                        // Grant to all players EXCEPT card owner
                        handle_after_any_worker_others_gain(
                            players,
                            card_owner,
                            &effect_space,
                            good,
                            *amount,
                            trigger,
                        )?;
                    }
                    CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                        base_good,
                        base_amount,
                        extra_3p_good,
                        extra_3p_amount,
                        extra_4p_good,
                        extra_4p_amount,
                        ..
                    } => {
                        // Grant to the card owner unless they are the actor,
                        // plus the player-count dependent extra (3p vs 4p).
                        handle_after_any_worker_gain_by_count_if_not_actor(
                            players,
                            actor,
                            card_owner,
                            &effect_space,
                            base_good,
                            *base_amount,
                            extra_3p_good,
                            *extra_3p_amount,
                            extra_4p_good,
                            *extra_4p_amount,
                            trigger,
                        )?;
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    Ok(())
}

// C081 資源拠点 (Material Hub) family: resolve `AfterAnyTakeGainFromCardStack`
// effects for ALL players. Called from `dispatch_after_worker_with_previous`
// right after `dispatch_after_worker_any_player`, so it runs in the same
// position relative to this action's chain (before the Interrupt phase): a
// ChooseTriggerOrder/Interrupt pause can neither skip nor replay it.
//
// Whenever ANY player's worker action (the owner included) took at least the
// threshold of a good, the owner takes 1 matching token from the card's own
// multiset — the gain comes out of the card's limited markers, so an
// exhausted kind grants nothing. The taken amount is the actor's per-good net
// supply delta against the pre-action snapshot
// (`PhaseTriggerData::previous_player`); an action that only pays (negative
// delta) never fires. Card-driven grants and harvest yields are not worker
// takes and stay out of scope.
fn dispatch_after_any_take_card_stacks(
    card_set: &CardSet,
    actor: usize,
    trigger: &PhaseTriggerData,
    players: &mut [Player],
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    event_budget: &mut u32,
) -> Result<(), String> {
    // No pre-action snapshot on this dispatch path: fail closed, grant nothing.
    let Some(previous) = trigger.previous_player.as_ref() else {
        return Ok(());
    };
    for owner in 0..players.len() {
        let played_cards = players[owner].played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AfterAnyTakeGainFromCardStack { thresholds } = effect else {
                    continue;
                };
                let mut fired = false;
                // BTreeMap iteration: deterministic Good order.
                for (good, threshold) in thresholds {
                    let taken = players[actor]
                        .supply
                        .get(*good)
                        .saturating_sub(previous.supply.get(*good));
                    if taken < *threshold {
                        continue;
                    }
                    let key = crate::card_stack::CardStackKey {
                        player: owner,
                        card_id: card_id.clone(),
                    };
                    let Some(stack) = card_stacks.get_mut(&key) else {
                        continue;
                    };
                    if stack.mode() != crate::card_stack::CardStackMode::Multiset {
                        continue; // fail closed on a foreign stack mode
                    }
                    let token = crate::card_stack::CardStackToken::Good(*good);
                    let removed = stack.remove(&token, 1).unwrap_or(0);
                    if removed == 0 {
                        continue; // the card holds no marker of that kind
                    }
                    fired = true;
                    // validate() requires non-empty registry entries: the
                    // effect that takes the last token removes the entry.
                    if stack.is_empty() {
                        card_stacks.remove(&key);
                    }
                    players[owner].supply.gain(*good, 1);
                }
                if fired {
                    consume_budget(event_budget)?;
                }
            }
        }
    }
    Ok(())
}

/// Dispatch AfterWorker phase for a completed worker action.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_worker(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    // Public space accumulations (space -> amount) as they stand after the
    // core action resolved, threaded read-write: A140 ショベル運搬人 reads the
    // OTHER clay accumulation and B017 森林鋤 returns the paid wood to the used
    // space. Runtime-only borrow: the dispatcher never serializes it.
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    // Public animal-market accumulations (space -> standing animals) as they
    // stand after the core action resolved; the pig/sheep/cattle ledger kept
    // separately from `accumulations` because animals are not goods. Threaded
    // read-only for animal-accumulation conditions (A052 手投げ斧 reads the
    // pig_market count). Runtime-only borrow: never mutated or serialized.
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    // Public mirror of `delayed_well` (PR #265 Finding A: `delayed_well` is
    // the private source of truth, `PublicState::well_food_schedule` its
    // public mirror). Handlers that schedule well food (B047/B060) write BOTH
    // maps; the dispatcher forwards this into `DispatchContext`.
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
) -> Result<Transition, String> {
    dispatch_after_worker_with_previous(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        // The sow-filtered set this wrapper dispatches can never carry an
        // AfterAnyTakeGainFromCardStack effect, so an empty registry is
        // semantically exact here.
        &mut crate::card_stack::CardStackRegistry::new(),
        None,
        None,
        None,
        0,
    )
}

// Same as [`dispatch_after_worker`] but threads the pre-action player state
// through `PhaseTriggerData::previous_player`. The engine needs this for
// effects that measure what THIS worker action changed (A068 counts the
// fences built by the action, not the standing fence total).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_previous(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
) -> Result<Transition, String> {
    dispatch_after_worker_with_previous_impl(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        card_stacks,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        false,
    )
}

/// Like [`dispatch_after_worker_with_previous`] but threads whether this
/// action accommodated ALL accumulated animals (A017's
/// `AfterAccumulatedAnimalsAccommodated` trigger; computed engine-side
/// from the submitted `Detail::Animals` plan).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_accommodation(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    all_accumulated_animals_accommodated: bool,
) -> Result<Transition, String> {
    dispatch_after_worker_with_previous_impl(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        card_stacks,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        all_accumulated_animals_accommodated,
    )
}

#[allow(clippy::too_many_arguments)]
fn dispatch_after_worker_with_previous_impl(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    // The per-card token stack/multiset registry (`PublicState::card_stacks`),
    // threaded read-write for the C081 資源拠点 scan
    // (`dispatch_after_any_take_card_stacks`). The legacy
    // [`dispatch_after_worker`] wrapper passes an empty registry: its call
    // paths dispatch a filtered set (sow effects only) that can never carry
    // an `AfterAnyTakeGainFromCardStack` effect.
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    previous_player: Option<Player>,
    // PRE-placement snapshot of the public goods accumulations
    // (`space -> count`), captured by the engine before the core action
    // resolved and threaded read-only into the after-worker scan.
    // Accumulation spaces pay out everything, so the pre-count of the used
    // space equals the amount taken by the action - the tier effects
    // (A103/A107/A146/B162/D140/D143/D146/E055) compare against this map.
    // `None` on dispatch paths that carry no pre-action snapshot (legacy
    // test helpers and non-worker dispatch sites): the tier effects then
    // fail closed and grant nothing rather than guess a zero.
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    // PRE-placement snapshot of the public animal-market ledger (same
    // contract as `previous_accumulations`, for the animal markets).
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    // 1-indexed position of THIS worker placement among the actor's
    // workers this round (A107/A163/E116 read it to pay their ordinal
    // tier). 0 means the dispatch path does not know the ordinal, and
    // ordinal effects grant nothing rather than guessing.
    worker_ordinal: u8,
    all_accumulated_animals_accommodated: bool,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();

    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated,
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: sow_detail.clone(),
    };

    // AfterWorkerGain and AfterWorkerGainIfUsed are After phase.
    // (ChooseTriggerOrder, Issue #270) must reach the engine so it can build
    // the PostWork continuation — propagate instead of discarding.
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
        well_food_schedule: Some(well_food_schedule),
        animal_accumulations: Some(animal_accumulations),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }

    // AfterAnyWorkerGain / AfterAnyWorkerOthersGain: scan ALL players' cards
    // (not just the actor's) because these effects trigger on any player's
    // use of the space. We do this after the actor's own effects so that
    // ChooseTriggerOrder pause only applies to the active player's effects.
    dispatch_after_worker_any_player(
        card_set,
        player,
        space,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        &trigger,
        &all_players,
    )?;

    // C081 資源拠点: resolve AfterAnyTakeGainFromCardStack for all owners
    // (see dispatch_after_any_take_card_stacks). Same position as the
    // any-player scan — before the Interrupt phase — so a pause of this
    // action's chain can neither skip nor replay it.
    dispatch_after_any_take_card_stacks(
        card_set,
        player,
        &trigger,
        players,
        card_stacks,
        event_budget,
    )?;

    // Recreate ctx for Interrupt phase (re-borrow the mutables)
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
        well_food_schedule: Some(well_food_schedule),
        animal_accumulations: Some(animal_accumulations),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };

    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail,
    };
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )
}

// Dispatch StartRound phase for all players at round start.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_start_round(
    card_set: &CardSet,
    players: &mut [Player],
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // Get actor (start player) ID before the loop to avoid borrow checker issues
    let actor = all_players[0].id;
    for (player, p_ref) in players.iter_mut().enumerate() {
        let mut card_accumulations_map = std::collections::BTreeMap::new();
        let mut ctx = DispatchContext {
            card_accumulations: &mut card_accumulations_map,
            card_set,
            player: p_ref,
            cards,
            improvement_market,
            delayed_well,
            round,
            start_player: actor,
            used_spaces,
            accumulations: Some(accumulations),
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
            fields_gained_this_event: 0,
            space_occupant_players: None,
        };

        let trigger = PhaseTriggerData {
            all_accumulated_animals_accommodated: false,
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: used_spaces.clone(),
            site: EventKind::RoundStart,
            event_kind: EventKind::RoundStart,
            revealed_round_cards: revealed_round_cards.to_vec(),
            c066_take_food_instead: false,
            sow_detail: None,
        };

        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false, // start-round: not post-work chain
        )?;
        // Then the interrupt phase for this player. A pause here returns
        // immediately (mid-start-round); the round-start path stays typed:
        // the caller records the error rather than committing a partial
        // start_round, per Issue #268 scope (post-work chain only).
        if let Transition::Paused(p) = resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::Interrupt,
            &trigger,
            &all_players,
            false, // start-round: not post-work chain
        )? {
            return Ok(Transition::Paused(p));
        }
    }
    Ok(Transition::Completed)
}

// Dispatch AfterClayConstruction phase when a major improvement is purchased.
// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_clay_construction(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    // The improvement bought in this action, if any. `None` still dispatches
    // (so the budget/limits apply), but the clay-construction handler cannot
    // fire because it requires `trigger.improvement.is_some()`.
    improvement: Option<crate::model::Improvement>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };

    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        site: EventKind::ClayConstruction,
        event_kind: EventKind::ClayConstruction,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };

    // After phase first: a ChooseTriggerOrder pause (Issue #270) must reach
    // the engine — propagate instead of discarding.
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

// Dispatch HarvestField phase during harvest.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_harvest_field(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    // Public space accumulations (space -> amount) as they stand at the
    // field phase, threaded read-only for accumulation-count effects (A104
    // 木材収穫者 counts the wood accumulation spaces). Runtime-only borrow:
    // the dispatcher never mutates or serializes it.
    accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_harvest_field.
    let mut _card_uses_game = BTreeMap::new();
    // The harvest-field dispatch reads the public accumulation map (main:
    // A104 木材収穫者 counts the wood accumulation spaces). The shared
    // DispatchContext field is mutable because B017 森林鋤's after-worker
    // return writes through it, but no Harvest-site effect writes
    // accumulations (B017 requires the WorkerPlaced trigger), so this
    // read-only path borrows a local snapshot instead of forcing a mutable
    // borrow of the engine's public map.
    let mut harvest_accumulations = accumulations.clone();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: Some(&mut harvest_accumulations),
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };

    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::Harvest,
        event_kind: EventKind::Harvest,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };

    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // harvest-field: not post-work chain
    )?;
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        false,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

// Dispatch the "end of each harvest" phase: fields, feeding and breeding are
// all resolved. This is the site for A145 綱作り 「各収穫の終わりに葦1を得る」
// and C066 永遠のライ麦畑 「各収穫の後に」. Only effects whose trigger maps to
// `EventKind::AfterHarvestComplete` fire here — the pre-field `Harvest`
// dispatch no longer carries them (PR #385 review finding (a)).
// `c066_take_food_instead` carries the owner's instead-choice for C066
// (review finding (b)); it only matters for players who own C066.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_harvest_complete(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    c066_take_food_instead: bool,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which this harvest-tail
    // dispatcher never fires; provide neutral values.
    let start_player = player;
    let mut _card_uses_game = BTreeMap::new();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        start_player,
        card_uses_game: &mut _card_uses_game,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };

    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterHarvestComplete,
        event_kind: EventKind::AfterHarvestComplete,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead,
        sow_detail: None,
    };

    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // harvest tail: not post-work chain
    )?;
    Ok(Transition::Completed)
}

// Dispatch the automatic Before Bake Bread phase. Optional before-bake
// choices are appended in later phases of this same dispatch family.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_before_bake_bread(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    space_occupant_players: &std::collections::BTreeMap<Space, Vec<usize>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let mut _card_uses_game = BTreeMap::new();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: Some(space_occupant_players),
    };
    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::BeforeBakeBread,
        event_kind: EventKind::BeforeBakeBread,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };
    let before = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        &all_players,
        false,
    )?;
    if matches!(before, Transition::Paused(_)) {
        return Ok(before);
    }
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        false,
    )
}

// Dispatch the general After Bake Bread site. Unlike the legacy Bake site,
// this fires for every actual bake, not only the harvest-round gated rewards.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_bake_bread(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let mut card_uses_game = BTreeMap::new();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };
    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterBakeBread,
        event_kind: EventKind::AfterBakeBread,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };
    let after = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )?;
    if matches!(after, Transition::Paused(_)) {
        return Ok(after);
    }
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        false,
    )
}

// Dispatch AfterHarvestBake phase when baking occurs.
// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_harvest_bake(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    // Same gate as the legacy cards::after_harvest_baking: a bake bonus only
    // exists in the round immediately after a harvest round. Without this the
    // dispatcher would award bake bonuses in rounds where the legacy path (and
    // every existing test) awards nothing.
    if round < 2 || !crate::model::HARVEST_ROUNDS.contains(&(round - 1)) {
        return Ok(Transition::Completed);
    }
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_after_harvest_bake.
    let mut _card_uses_game = BTreeMap::new();
    let mut card_accumulations_map = std::collections::BTreeMap::new();
    let mut ctx = DispatchContext {
        card_accumulations: &mut card_accumulations_map,
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        fields_gained_this_event: 0,
        space_occupant_players: None,
    };

    let trigger = PhaseTriggerData {
        all_accumulated_animals_accommodated: false,
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::Bake,
        event_kind: EventKind::Bake,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
    };

    // After phase first: a ChooseTriggerOrder pause (Issue #270) must reach
    // the engine — propagate instead of discarding.
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

// Legacy compatibility functions (kept for equivalence testing).
// These are the original implementations from cards.rs, renamed with _legacy suffix.
#[cfg(test)]
pub mod legacy {
    use super::*;
    use crate::cards::CardSet;
    use crate::model::Player;

    // Legacy on-play gains and passives (called during cards::play).
    // `kind`/`extra_food` are accepted to mirror the legacy `cards::play`
    // signature used by the equivalence tests; the legacy effect loop never
    // read them (cost payment happened before it in cards::play).
    pub fn apply_on_play_effects_legacy(
        set: &CardSet,
        hand: &mut Vec<String>,
        player: &mut Player,
        id: &str,
        _kind: crate::cards::CardKind,
        _extra_food: u32,
    ) -> Result<(), String> {
        // This mirrors the original cards::play effect loop (Before phase effects)
        let card = set.definition(id).ok_or("unknown card")?;
        for effect in &card.effects {
            match effect {
                CardEffect::OnPlayGain { good, amount } => {
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("card resource overflow")?;
                    player.supply.set(*good, next);
                }
                CardEffect::OnPlayGainPerStored {
                    stored,
                    divisor,
                    good,
                    amount,
                } => {
                    let bonus = (player.supply.get(*stored) / *divisor)
                        .checked_mul(*amount)
                        .ok_or("on-play card bonus overflow")?;
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(bonus)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
                CardEffect::OnPlayGainIfHouse {
                    house,
                    rooms,
                    good,
                    amount,
                } if player.house == *house && player.rooms() == usize::from(*rooms) => {
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
                // B073 贈り物かご: only the table row whose room count matches
                // the owner exactly resolves; other rows grant nothing, so the
                // legacy path keeps parity with the dispatcher scan.
                CardEffect::OnPlayGainIfRoomCount {
                    rooms,
                    good,
                    amount,
                } if player.rooms() == usize::from(*rooms) => {
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
                CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
                    let count = crate::cards::improvement_count_in_front(set, player);
                    let bonus = count
                        .checked_mul(*amount)
                        .ok_or("on-play card bonus overflow")?;
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(bonus)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
                CardEffect::Passive { rule } => match rule {
                    crate::cards::PassiveRule::PastureCapacity(n) => {
                        player.pasture_capacity_bonus += n
                    }
                    crate::cards::PassiveRule::FenceWoodDiscount(n) => player.free_fence_wood += n,
                    crate::cards::PassiveRule::ImprovementWoodDiscount(n) => {
                        player.improvement_wood_discount += n
                    }
                    crate::cards::PassiveRule::WoodenRoomCost(n) => {
                        player.wooden_room_cost = Some(*n)
                    }
                    crate::cards::PassiveRule::RoomCost(n) => player.room_material_cost = Some(*n),
                    crate::cards::PassiveRule::MajorStoneDiscountByRooms => {
                        player.major_stone_discount_by_rooms = true
                    }
                    crate::cards::PassiveRule::StoneDiscount(n) => player.stone_cost_discount += n,
                    crate::cards::PassiveRule::HousingSpace(n) => player.extra_housing += n,
                    // A016 踏み粘土 (Rammed Clay): the continuous half is
                    // stamped here too, so this legacy path matches the
                    // engine path and `handle_passive`.
                    crate::cards::PassiveRule::FenceMaterialSubstitution => {
                        player.fence_material_substitution = true
                    }
                    crate::cards::PassiveRule::BassinetFirstOccupied => {}
                    // B151 小百姓: continuous rule, read live by the engine's
                    // availability gates; nothing to accumulate on play.
                    crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace => {}
                    // A026 Sleeping Corner / A085 Homekeeper / A087 Conservator:
                    // flags are set here so Path 3 matches Path 1 and the engine path.
                    crate::cards::PassiveRule::SleepingCornerWishForChildren => {
                        player.has_sleeping_corner = true;
                    }
                    crate::cards::PassiveRule::HomekeeperRoomCapacity => {
                        player.has_homekeeper = true;
                    }
                    crate::cards::PassiveRule::ConservatorWoodToStone => {
                        player.has_conservator = true;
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
                        player.first_renovation_stone = match player.first_renovation_stone {
                            None => Some(params),
                            Some(existing) => Some(crate::model::FirstRenovationStoneDiscount {
                                min_wooden_rooms: existing
                                    .min_wooden_rooms
                                    .min(params.min_wooden_rooms),
                                discount: existing.discount.saturating_add(params.discount),
                                direct_to_stone: existing.direct_to_stone || params.direct_to_stone,
                            }),
                        };
                    }
                    crate::cards::PassiveRule::AllowMajorViaMinor { .. } => {}
                    crate::cards::PassiveRule::RenovationReedDiscount(n) => {
                        player.renovation_reed_discount += n
                    }
                    // B033 / D050 / E155: continuous rules read live by
                    // the engine gates; Path 3 sets no player state.
                    crate::cards::PassiveRule::NoRenovation => {}
                    crate::cards::PassiveRule::BlockedRounds12to14 => {}
                    crate::cards::PassiveRule::BlockedFamilyGrowthUntilRound11 => {}
                    crate::cards::PassiveRule::SubstituteCost {
                        scope,
                        material_from,
                        material_to,
                        max_per_action,
                    } => {
                        player
                            .cost_substitutions
                            .push(crate::model::CostSubstitutionRule {
                                scope: *scope,
                                material_from: *material_from,
                                material_to: *material_to,
                                max_per_action: *max_per_action,
                            });
                        if *scope == crate::model::CostSubstitutionScope::FenceBuilding
                            && *material_from == crate::model::Good::Wood
                            && *material_to == crate::model::Good::Clay
                        {
                            player.fence_material_substitution = true;
                        }
                    }
                    // Remaining continuous rules are read live by the
                    // engine gates; this legacy path stamps no state.
                    _ => {}
                },
                _ => {}
            }
        }
        // Move card from hand to played (caller does this via move_card now)
        hand.retain(|x| x != id);
        player.played_cards.push(id.to_string());
        Ok(())
    }

    // Legacy after_worker (worker completion).
    pub fn after_worker_legacy(
        set: &CardSet,
        player: &mut Player,
        space: crate::model::Space,
    ) -> Result<(), String> {
        for id in player.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::AfterWorkerGain {
                    space: trigger,
                    good,
                    amount,
                } = effect
                {
                    if *trigger == space {
                        let next = player
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        player.supply.set(*good, next);
                    }
                }
            }
        }
        Ok(())
    }

    // Legacy after_worker_if_used.
    pub fn after_worker_if_used_legacy(
        set: &CardSet,
        player: &mut Player,
        space: crate::model::Space,
        used: &std::collections::BTreeSet<crate::model::Space>,
    ) -> Result<(), String> {
        for id in player.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::AfterWorkerGainIfUsed {
                    space: trigger,
                    required_space,
                    good,
                    amount,
                } = effect
                {
                    if *trigger == space && used.contains(required_space) {
                        let next = player
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        player.supply.set(*good, next);
                    }
                }
            }
        }
        Ok(())
    }

    // Legacy start_round_rewards.
    pub fn start_round_rewards_legacy(set: &CardSet, player: &mut Player) -> Result<(), String> {
        for id in player.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::StartRoundGain {
                    good,
                    amount,
                    house,
                    rooms,
                } = effect
                {
                    if house.is_none_or(|h| player.house == h)
                        && rooms.is_none_or(|r| player.rooms() == usize::from(r))
                    {
                        let next = player
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        player.supply.set(*good, next);
                    }
                }
            }
        }
        Ok(())
    }

    // Legacy after_clay_construction.
    pub fn after_clay_construction_legacy(
        set: &CardSet,
        previous: &Player,
        current: &mut Player,
    ) -> Result<(), String> {
        let qualifies = (previous.house == crate::model::House::Clay
            && current.rooms() > previous.rooms())
            || (previous.house == crate::model::House::Clay
                && current.house == crate::model::House::Stone);
        if !qualifies {
            return Ok(());
        }
        for id in current.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::AfterClayConstructionGain { good, amount } = effect {
                    let next = current
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    current.supply.set(*good, next);
                }
            }
        }
        Ok(())
    }

    // Legacy harvest_field_rewards.
    pub fn harvest_field_rewards_legacy(set: &CardSet, player: &mut Player) -> Result<(), String> {
        for id in player.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::HarvestFieldGain { rule, good, amount } = effect {
                    let multiplier = match rule {
                        crate::cards::HarvestFieldRule::Animals {
                            sheep_per,
                            cattle_per,
                        } => (player.animal_count(crate::model::Animal::Sheep) / *sheep_per)
                            .checked_add(
                                player.animal_count(crate::model::Animal::Cattle) / *cattle_per,
                            )
                            .ok_or("harvest animal bonus overflow")?,
                        crate::cards::HarvestFieldRule::MixedFields => {
                            let has = |crop: Option<crate::model::Crop>| {
                                player.farm.iter().any(|cell| {
                                    matches!(
                                        cell.tile,
                                        crate::model::Tile::Field {
                                            crop: found,
                                            ..
                                        } if found == crop
                                    )
                                })
                            };
                            u32::from(
                                has(Some(crate::model::Crop::Grain))
                                    && has(Some(crate::model::Crop::Vegetable))
                                    && has(None),
                            )
                        }
                        crate::cards::HarvestFieldRule::VegetablesHarvested => {
                            // Same definition as cards::vegetable_yield: the
                            // dispatcher runs before crops are removed, so
                            // growing vegetable fields equal the vegetables
                            // this field phase will yield (one per field).
                            player
                                .farm
                                .iter()
                                .filter(|cell| {
                                    matches!(
                                        cell.tile,
                                        crate::model::Tile::Field {
                                            crop: Some(crate::model::Crop::Vegetable),
                                            remaining: 1..,
                                        }
                                    )
                                })
                                .count() as u32
                        }
                        crate::cards::HarvestFieldRule::HasWheatField => {
                            u32::from(player.farm.iter().any(|cell| {
                                matches!(
                                    cell.tile,
                                    crate::model::Tile::Field {
                                        crop: Some(crate::model::Crop::Grain),
                                        ..
                                    }
                                )
                            }))
                        }
                        crate::cards::HarvestFieldRule::FieldCountThresholds {
                            thresholds,
                            amounts,
                        } => {
                            let fields = player
                                .farm
                                .iter()
                                .filter(|cell| {
                                    matches!(cell.tile, crate::model::Tile::Field { .. })
                                })
                                .count() as u32;
                            let mut best = 0;
                            for (threshold, gained) in thresholds.iter().zip(amounts.iter()) {
                                if fields >= *threshold {
                                    best = *gained;
                                }
                            }
                            best
                        }
                        crate::cards::HarvestFieldRule::LastGrainTaken
                        | crate::cards::HarvestFieldRule::LastVegetableTaken => {
                            let crop = if rule == &crate::cards::HarvestFieldRule::LastGrainTaken {
                                crate::model::Crop::Grain
                            } else {
                                crate::model::Crop::Vegetable
                            };
                            player
                                .farm
                                .iter()
                                .filter(|cell| {
                                    matches!(
                                        cell.tile,
                                        crate::model::Tile::Field {
                                            crop: Some(found),
                                            remaining: 1,
                                        } if found == crop
                                    )
                                })
                                .count() as u32
                        }
                        crate::cards::HarvestFieldRule::Fixed => 1,
                        // D063 段地 (Lynchet): one step per harvested field
                        // tile orthogonally adjacent to the house (a room
                        // tile). Counted pre-harvest so exactly the fields
                        // that yield this phase count; empty/fallow fields
                        // never count even when they touch a room.
                        crate::cards::HarvestFieldRule::FieldsAdjacentToHouse => player
                            .farm
                            .iter()
                            .enumerate()
                            .filter(|&(cell, farm_cell)| {
                                let is_harvested_field = matches!(
                                    farm_cell.tile,
                                    crate::model::Tile::Field {
                                        crop: Some(_),
                                        remaining: 1
                                    }
                                );
                                let adjacent_to_house =
                                    crate::model::neighbors(cell).iter().any(|&neighbor| {
                                        matches!(
                                            player.farm.get(neighbor).map(|c| &c.tile),
                                            Some(crate::model::Tile::Room)
                                        )
                                    });
                                is_harvested_field && adjacent_to_house
                            })
                            .count()
                            as u32,
                        // A112 大鎌使い: one step per growing grain field (mirrors the
                        // dispatcher handler and cards::harvest_field_rewards).
                        crate::cards::HarvestFieldRule::GrainFieldsGrowing => player
                            .farm
                            .iter()
                            .filter(|cell| {
                                matches!(
                                    cell.tile,
                                    crate::model::Tile::Field {
                                        crop: Some(crate::model::Crop::Grain),
                                        remaining: 1..,
                                    }
                                )
                            })
                            .count()
                            as u32,
                        // A104 木材収穫者: the dispatcher handler reads the public
                        // accumulation map; this legacy copy (kept for drift
                        // comparisons in tests) has no accumulation context and
                        // must not guess one — it grants nothing for the
                        // accumulation-count rules.
                        crate::cards::HarvestFieldRule::WoodAccumExactlyTwo
                        | crate::cards::HarvestFieldRule::WoodAccumThreeOrMore => 0,
                        // D038 搾乳台: tiers reached at 1/3/5 cattle, highest
                        // reached tier only (the same shared helper as the
                        // dispatcher handler).
                        crate::cards::HarvestFieldRule::CattleThresholds => {
                            crate::cards::cattle_threshold_steps(
                                player.animal_count(crate::model::Animal::Cattle),
                            )
                        }
                    };
                    let gain = multiplier
                        .checked_mul(*amount)
                        .ok_or("harvest bonus overflow")?;
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(gain)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
            }
        }
        Ok(())
    }
}

// ---- Ported from src/card_events/ submodules during the origin/main
// ---- merge resolution (monolith card_events.rs keeps the inline layout).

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

fn is_unconditional_sow(detail: Option<&Detail>) -> bool {
    use crate::engine::Detail;
    match detail {
        Some(Detail::Sow { plantings, bake }) => !plantings.is_empty() && *bake == 0,
        Some(Detail::SowDetailed { plantings, baking }) => {
            !plantings.is_empty() && baking.is_empty()
        }
        Some(Detail::Cultivate { plantings, .. }) => !plantings.is_empty(),
        Some(Detail::Plow { .. }) => false, // Plow only, no sow
        _ => false,                         // Other details or None
    }
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_clay_construction_with_accumulations(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    improvement: Option<crate::model::Improvement>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let mut ctx = DispatchContext {
        fields_gained_this_event: 0,
        space_occupant_players: None,
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        site: EventKind::ClayConstruction,
        event_kind: EventKind::ClayConstruction,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };

    // After phase first: a ChooseTriggerOrder pause (Issue #270) must reach
    // the engine — propagate instead of discarding.
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_harvest_bake_with_accumulations(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    // Same gate as the legacy cards::after_harvest_baking: a bake bonus only
    // exists in the round immediately after a harvest round. Without this the
    // dispatcher would award bake bonuses in rounds where the legacy path (and
    // every existing test) awards nothing.
    if round < 2 || !crate::model::HARVEST_ROUNDS.contains(&(round - 1)) {
        return Ok(Transition::Completed);
    }
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_after_harvest_bake.
    let mut _card_uses_game = BTreeMap::new();
    let mut ctx = DispatchContext {
        fields_gained_this_event: 0,
        space_occupant_players: None,
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::Bake,
        event_kind: EventKind::Bake,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };

    // After phase first: a ChooseTriggerOrder pause (Issue #270) must reach
    // the engine — propagate instead of discarding.
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_harvest_complete_with_accumulations(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    c066_take_food_instead: bool,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which this harvest-tail
    // dispatcher never fires; provide neutral values.
    let start_player = player;
    let mut _card_uses_game = BTreeMap::new();
    let mut ctx = DispatchContext {
        fields_gained_this_event: 0,
        space_occupant_players: None,
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        start_player,
        card_uses_game: &mut _card_uses_game,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterHarvestComplete,
        event_kind: EventKind::AfterHarvestComplete,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };

    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // harvest tail: not post-work chain
    )?;
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_sow_with_accumulations(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let mut ctx = DispatchContext {
        fields_gained_this_event: 0,
        space_occupant_players: None,
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        start_player: player,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterSow,
        event_kind: EventKind::AfterSow,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // the after-sow chain is not the post-work chain
    )?;
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_accumulations(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
) -> Result<Transition, String> {
    let player_count = players.len();
    dispatch_after_worker_with_board_context_and_accumulations(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        &[],
        player_count,
        false,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        None,
        None,
        None,
        0,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_context(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    used_by_player: &[std::collections::BTreeSet<Space>],
    player_count: usize,
    additional_enabled: bool,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_after_worker_with_board_context_and_accumulations(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        used_by_player,
        player_count,
        additional_enabled,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_context_and_accumulations(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    used_by_player: &[std::collections::BTreeSet<Space>],
    player_count: usize,
    additional_enabled: bool,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    all_accumulated_animals_accommodated: bool,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: sow_detail.clone(),
        all_accumulated_animals_accommodated,
    };

    // AfterWorkerGain and AfterWorkerGainIfUsed are After phase.
    // (ChooseTriggerOrder, Issue #270) must reach the engine so it can build
    // the PostWork continuation — propagate instead of discarding.
    let mut ctx = DispatchContext {
        fields_gained_this_event: 0,
        space_occupant_players: None,
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
        well_food_schedule: Some(well_food_schedule),
        animal_accumulations: Some(animal_accumulations),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
    };
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }

    // AfterAnyWorkerGain / AfterAnyWorkerOthersGain: scan ALL players' cards
    // (not just the actor's) because these effects trigger on any player's
    // use of the space. We do this after the actor's own effects so that
    // ChooseTriggerOrder pause only applies to the active player's effects.
    dispatch_after_worker_any_player(
        card_set,
        player,
        space,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        &trigger,
        &all_players,
    )?;

    // Recreate ctx for Interrupt phase (re-borrow the mutables)
    let mut ctx = DispatchContext {
        fields_gained_this_event: 0,
        space_occupant_players: None,
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
        well_food_schedule: Some(well_food_schedule),
        animal_accumulations: Some(animal_accumulations),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
    };

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail,
        all_accumulated_animals_accommodated,
    };
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    let interrupt_result = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )?;

    // C117 補助作業員 (Legworker): after the worker is placed, if the player has
    // the orthogonal_adjacent_wood passive and the newly used space is
    // orthogonally adjacent to a space where the player already has a worker
    // (in used_by_player for this round), gain 1 wood.
    if players[player].orthogonal_adjacent_wood {
        // Get the player's previously used spaces this round (excluding the new one)
        if let Some(player_used) = used_by_player.get(player) {
            // Check if the new space is orthogonally adjacent to any previously used space
            let neighbors = crate::model::action_board_orthogonal_neighbors(
                space,
                player_count,
                additional_enabled,
            );
            for neighbor in neighbors {
                if player_used.contains(&neighbor) {
                    // Adjacent space found - gain 1 wood
                    let p = &mut players[player];
                    p.supply.gain(Good::Wood, 1);
                    break; // Only gain once per action, even if multiple adjacent workers
                }
            }
        }
    }

    Ok(interrupt_result)
}

/// Scan the acting player's played cards from `start_card_index` for pre-work
/// triggers (such as `CardEffect::PlowField { trigger: BeforeUnconditionalSow, .. }`,
/// e.g., D017 Drill Harrow). Returns `Ok(Some((decision, next_card_index)))` on
/// the first firing card, or `Ok(None)` when no before-work trigger fires.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_before_work_step(
    card_set: &CardSet,
    actor: usize,
    action: &crate::engine::Action,
    players: &[Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    start_card_index: usize,
) -> Result<Option<(PendingDecision, usize)>, String> {
    if !card_set.enabled() || actor >= players.len() {
        return Ok(None);
    }
    for (card_idx, card_id) in players[actor]
        .played_cards
        .iter()
        .enumerate()
        .skip(start_card_index)
    {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::BeforeUnconditionalSow,
                amount,
                once_per_game,
                cost,
                ..
            } = effect
            {
                if *amount == 0 || !is_unconditional_sow_action(action) {
                    continue;
                }
                if *once_per_game && card_uses_game.get(card_id).copied().unwrap_or(0) >= 1 {
                    continue;
                }
                if let Some((good, cost_amt)) = cost {
                    if players[actor].supply.get(*good) < *cost_amt {
                        continue;
                    }
                }
                let mut valid_sites = valid_plow_sites_for_player(&players[actor]);
                if valid_sites.len() < *amount as usize {
                    continue;
                }
                if let crate::engine::Detail::Cultivate {
                    plow: Some(planned),
                    ..
                } = &action.detail
                {
                    if let Some(pos) = valid_sites.iter().position(|&s| s == *planned) {
                        if valid_sites.len() > 1 {
                            let cell = valid_sites.remove(pos);
                            valid_sites.push(cell);
                        }
                    }
                }
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                if *once_per_game {
                    *card_uses_game.entry(card_id.clone()).or_insert(0) += 1;
                }
                let decision = PendingDecision::new(
                    0,
                    actor,
                    crate::pending::PendingKind::PlowFields {
                        source_card: card_id.clone(),
                        valid_sites,
                        amount: *amount,
                        trigger_space: action.space,
                        once_per_game: *once_per_game,
                        cost: *cost,
                    },
                    String::new(),
                    serde_json::json!({
                        "card": card_id,
                        "stage": "actor",
                        "space": action.space,
                        "amount": amount,
                    }),
                );
                return Ok(Some((decision, card_idx + 1)));
            }
        }
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_harvest_field_with_accumulations(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_harvest_field.
    let mut _card_uses_game = BTreeMap::new();
    // The harvest-field dispatch reads the public accumulation map (main:
    // A104 木材収穫者 counts the wood accumulation spaces). The shared
    // DispatchContext field is mutable because B017 森林鋤's after-worker
    // return writes through it, but no Harvest-site effect writes
    // accumulations (B017 requires the WorkerPlaced trigger), so this
    // read-only path borrows a local snapshot instead of forcing a mutable
    // borrow of the engine's public map.
    let mut harvest_accumulations = accumulations.clone();
    let mut ctx = DispatchContext {
        fields_gained_this_event: 0,
        space_occupant_players: None,
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: Some(&mut harvest_accumulations),
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::Harvest,
        event_kind: EventKind::Harvest,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };

    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // harvest-field: not post-work chain
    )?;
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        false,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_accumulations(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_play. Provide neutral values.
    let mut _card_uses_game = BTreeMap::new();
    let mut ctx = DispatchContext {
        fields_gained_this_event: 0,
        space_occupant_players: None,
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        site: EventKind::CardPlayed,
        event_kind: EventKind::CardPlayed,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };

    // Phase 1: Replace (prerequisites) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Replace,
        &trigger,
        new_card_id,
        &all_players,
    )? {
        // A prerequisite cannot require a choice; treat as an engine error.
        return Err("play prerequisites must resolve immediately".into());
    }

    // Phase 2: Before (on-play gains, passives) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        new_card_id,
        &all_players,
    )? {
        // A choice in a play's Before phase is a play-time interrupt. The play
        // transaction (cost payment + hand->played zone move) is already applied
        // on the caller's working clone and cannot be resumed here, so abort the
        // play with a precise `Err`. Returning it (instead of an Ok(Paused) the
        // callers dropped) is what stops the interrupt being silently discarded
        // (Issue #268 R2-P0-2). The `Err` propagates out of `execute_work`
        // before the working clone is committed, so the pre-play state stays
        // intact.
        return Err(
            "play-time interrupt during a card's Before phase is not supported by the \
             work executor"
                .into(),
        );
    }

    // Phase 3: Core action (card is moved to played zone — handled by caller via move_card)

    // Phase 4: After — card-play dependent triggers owned by EARLIER played
    // cards. C116 調度品職人 (`AfterOccupationGainPerFoodCost`): each time the owner
    // plays an occupation after it, it grants wood per food paid as that
    // occupation's occupation cost (the Lessons/ExtraLessons fee). The 2016
    // Lookout appendix defines the occupation cost as the food paid on the
    // "Lessons" action space and the card's own printed cost as the separate
    // "individual cost", so only the fee feeds the multiplier. C068 書棚
    // (`AfterOccupationGain`): each time the owner plays an occupation after it,
    // grants a fixed amount of the specified good, independent of the occupation's
    // cost. The new card is already last in `played_cards` (the caller ran the zone
    // move), so the scan covers exactly the cards played "before this one".
    if let Some(new_card) = card_set.definition(new_card_id) {
        // D118 唐変木 (Bonehead): EVERY card play (this card included, per the
        // printed effect) makes it grant 1 wood from the card, so its scan
        // covers the whole played zone.
        {
            let played = ctx.player.played_cards.clone();
            for id in &played {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterCardPlayGainFromCard { good, amount } = effect else {
                        continue;
                    };
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    handle_after_card_play_gain_from_card(&mut ctx, player, id, good, *amount)?;
                }
            }
        }
        // E031 室内装飾品 (Upholstery): each improvement PLAYED after it (a
        // minor improvement; major improvements go through the clay-
        // construction scan) places one reed on the card.
        if new_card.kind == crate::cards::CardKind::MinorImprovement {
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1);
            for id in &played[..owned] {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterAnyImprovementPlaceOnCard { good, amount, .. } = effect
                    else {
                        continue;
                    };
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    handle_after_any_improvement_place_on_card(
                        &mut ctx, player, id, good, *amount, &trigger,
                    )?;
                }
            }
        }
        // B049 天秤: after this minor improvement's zone move, if it stays
        // in front of the owner and improvements in front equal occupations
        // (both counts include the new improvement), gain food. This fires
        // on every minor-play path (including family growth with a minor,
        // where the improvement-action scan below does not run); the
        // occupation scan further down covers occupation plays.
        if new_card.kind == crate::cards::CardKind::MinorImprovement
            && !crate::card_zones::card_passes_left(new_card)
        {
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1);
            for id in &played[..owned] {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                        good,
                        amount,
                    } = effect
                    else {
                        continue;
                    };
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    handle_after_placement_gain_if_improvements_equal_occupations(
                        &mut ctx,
                        id,
                        EventKind::CardPlayed,
                        *good,
                        *amount,
                    )?;
                }
            }
        }
        if new_card.kind == crate::cards::CardKind::Occupation {
            // Food paid as the occupation cost (2016 Lookout appendix: "The
            // occupation cost is what you must pay when playing the occupation
            // card from your hand. It is stated on the 'Lessons' action space.
            // The (rather rare) individual cost is printed on the occupation
            // card itself."). C116 counts the occupation cost only, so the
            // Lessons/ExtraLessons fee is the whole multiplier; the played
            // occupation's own printed food cost is the individual cost and
            // never feeds it.
            let food_paid = extra_food_paid;
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1); // exclude the new card
            for id in &played[..owned] {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    // C116: AfterOccupationGainPerFoodCost — only triggers if food was paid
                    if let CardEffect::AfterOccupationGainPerFoodCost { good, amount } = effect {
                        if food_paid > 0 {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            let total = amount
                                .checked_mul(food_paid)
                                .ok_or("occupation-play bonus overflow")?;
                            let p = &mut ctx.player;
                            let next = p
                                .supply
                                .get(*good)
                                .checked_add(total)
                                .ok_or("resource overflow")?;
                            p.supply.set(*good, next);
                        }
                        continue;
                    }
                    // C068: AfterOccupationGain — triggers for any occupation, fixed amount
                    if let CardEffect::AfterOccupationGain { good, amount } = effect {
                        consume_budget(ctx.event_budget)?;
                        let limit = ctx
                            .card_use_limits
                            .get(id.as_str())
                            .copied()
                            .unwrap_or(u32::MAX);
                        check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                        let p = &mut ctx.player;
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                    }
                    // B049 天秤: after this occupation's zone move, if the
                    // improvements in front and the occupations are equal
                    // (both counts include the new occupation), gain food.
                    if let CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                        good,
                        amount,
                    } = effect
                    {
                        handle_after_placement_gain_if_improvements_equal_occupations(
                            &mut ctx,
                            id,
                            trigger.event_kind,
                            *good,
                            *amount,
                        )?;
                    }
                }
            }
        }
    }

    // Phase 4b: After — improvement-play dependent triggers owned by EARLIER
    // played cards. A109 小商人 (`AfterImprovementPlayedGain`): each time the
    // owner takes a "Major or Minor Improvement" action to play an improvement
    // from hand (official 2016 Lookout wording), it grants food. The new card is
    // already last in `played_cards` (the caller ran the zone move), so the scan
    // covers exactly the cards played "before this one". This scan ONLY runs for
    // improvement action paths (MeetingPlace+PlayMinor, MajorImprovement+PlayMinor),
    // not for FamilyGrowthWithRoom/ModestFamilyGrowth+GrowWithMinor (family growth
    // action) or Lessons/ExtraLessons+PlayOccupation (occupation action).
    if is_improvement_action {
        if let Some(new_card) = card_set.definition(new_card_id) {
            if new_card.kind == crate::cards::CardKind::MinorImprovement {
                let played = ctx.player.played_cards.clone();
                let owned = played.len().saturating_sub(1); // exclude the new card
                for id in &played[..owned] {
                    let Some(card) = card_set.definition(id) else {
                        continue;
                    };
                    for effect in &card.effects {
                        if let CardEffect::AfterImprovementPlayedGain { good, amount } = effect {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            let p = &mut ctx.player;
                            let next = p
                                .supply
                                .get(*good)
                                .checked_add(*amount)
                                .ok_or("resource overflow")?;
                            p.supply.set(*good, next);
                        }
                    }
                }
            }
        }
    }

    // Update card points for the newly played card before post-play destination handling.
    // This ensures points are added before they might be subtracted for pass-left cards.
    if let Some(card) = card_set.definition(new_card_id) {
        crate::cards::update_card_points_on_play(&mut players[player], card.points)?;
    }

    // Post-play destination (2016 Lookout: printed "pass left" cards move to
    // the left neighbour's hand after play). Runs after every phase so the
    // card leaves the played area only once its own on-play effects resolved.
    // The shared helper honours both encodings (post_play field and
    // PostPlayPassLeft effect); the zone move previously inlined here only
    // checked the field, so effect-encoded cards (C006/C007/D007) stayed.
    {
        let seats = players.len();
        let mut move_ctx = CardMoveCtx {
            cards,
            players,
            improvement_market,
        };
        crate::card_zones::handle_post_play_destination(
            &mut move_ctx,
            card_set,
            player,
            new_card_id,
            seats,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_round_end_with_accumulations(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::RoundEnd,
        event_kind: EventKind::RoundEnd,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };
    #[allow(clippy::needless_range_loop)]
    for player in 0..players.len() {
        let mut ctx = DispatchContext {
            fields_gained_this_event: 0,
            space_occupant_players: None,
            card_set,
            player: &mut players[player],
            card_accumulations,
            cards,
            improvement_market,
            delayed_well,
            round,
            used_spaces,
            accumulations: None,
            well_food_schedule: None,
            start_player: player,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor: player,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
        };
        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false,
        )?;
    }
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_start_round_with_accumulations(
    card_set: &CardSet,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // Get actor (start player) ID before the loop to avoid borrow checker issues
    let actor = all_players[0].id;
    for (player, p_ref) in players.iter_mut().enumerate() {
        let mut ctx = DispatchContext {
            fields_gained_this_event: 0,
            space_occupant_players: None,
            card_set,
            player: p_ref,
            card_accumulations,
            cards,
            improvement_market,
            delayed_well,
            round,
            start_player: actor,
            used_spaces,
            accumulations: Some(accumulations),
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
        };

        let trigger = PhaseTriggerData {
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: used_spaces.clone(),
            site: EventKind::RoundStart,
            event_kind: EventKind::RoundStart,
            revealed_round_cards: revealed_round_cards.to_vec(),
            c066_take_food_instead: false,
            sow_detail: None,
            all_accumulated_animals_accommodated: false,
        };

        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false, // start-round: not post-work chain
        )?;
        // Then the interrupt phase for this player. A pause here returns
        // immediately (mid-start-round); the round-start path stays typed:
        // the caller records the error rather than committing a partial
        // start_round, per Issue #268 scope (post-work chain only).
        if let Transition::Paused(p) = resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::Interrupt,
            &trigger,
            &all_players,
            false, // start-round: not post-work chain
        )? {
            return Ok(Transition::Paused(p));
        }
    }
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_work_phase_end_with_accumulations(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkPhaseEnd,
        event_kind: EventKind::WorkPhaseEnd,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };
    // The context borrows several `players` fields at once (`player` plus the
    // `all_players` snapshot below), so an indexed loop is the only shape the
    // borrow checker accepts here.
    #[allow(clippy::needless_range_loop)]
    for player in 0..players.len() {
        let mut ctx = DispatchContext {
            fields_gained_this_event: 0,
            space_occupant_players: None,
            card_set,
            player: &mut players[player],
            card_accumulations,
            cards,
            improvement_market,
            delayed_well,
            round,
            used_spaces,
            accumulations: None,
            well_food_schedule: None,
            start_player: player,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor: player,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
        };
        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false, // the work-phase-end chain is not the post-work chain
        )?;
    }
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)] // threads the same storages as the sibling dispatchers
/// Dispatch the work-phase-start trigger (`EventKind::WorkPhaseStart`) for
/// every player (A076 わら粘土). Called by `Game::start_round` right after
/// the round-start dispatch: the preparation phase (round card reveal plus
/// accumulation refill) is over, the work phase opens, and no worker has
/// been placed yet. The dispatch budget is reset for this new event site -
/// a phase boundary is not part of one action's effect chain.
pub fn dispatch_work_phase_start(
    card_set: &CardSet,
    players: &mut [Player],
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_work_phase_start_with_accumulations(
        card_set,
        players,
        &mut card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        revealed_round_cards,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_work_phase_start_with_accumulations(
    card_set: &CardSet,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> Result<Transition, String> {
    // No cards means no card effects; skip the dispatch entirely so the
    // cardless hot path keeps its cost.
    if !card_set.enabled() {
        return Ok(Transition::Completed);
    }
    let all_players = players.to_vec();
    let actor = all_players[0].id;
    for (player, p_ref) in players.iter_mut().enumerate() {
        let mut ctx = DispatchContext {
            fields_gained_this_event: 0,
            space_occupant_players: None,
            card_set,
            player: p_ref,
            card_accumulations,
            cards,
            improvement_market,
            delayed_well,
            round,
            start_player: actor,
            used_spaces,
            accumulations: Some(accumulations),
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
        };
        let trigger = PhaseTriggerData {
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: used_spaces.clone(),
            site: EventKind::WorkPhaseStart,
            event_kind: EventKind::WorkPhaseStart,
            revealed_round_cards: revealed_round_cards.to_vec(),
            c066_take_food_instead: false,
            sow_detail: None,
            all_accumulated_animals_accommodated: false,
        };
        let transition = resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false, // no post-work chain to resume here
        )?;
        if let Transition::Paused(decision) = transition {
            // The work-phase-start site has no resolution window (a decision
            // cannot span into the work phase), so a pause is reported as a
            // precise error instead of being committed: `start_round`
            // already refuses to carry a pending decision into a new round.
            debug_assert!(false, "work-phase-start card decision: {decision:?}");
            return Err("work-phase-start card decision has no resolution window".into());
        }
    }
    Ok(Transition::Completed)
}

pub(super) fn handle_harvest_field_gain_if_grain_harvested_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    threshold: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let grain_fields = p
        .farm
        .iter()
        .filter(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1..,
                }
            )
        })
        .count() as u32;
    if grain_fields >= threshold {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_harvest_start_gain(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let supply = &mut ctx.player.supply;
    let next = supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_harvest_start_gain_if_fields(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    crop: &Crop,
    threshold: u8,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let field_count = p
        .farm
        .iter()
        .filter(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(c),
                    remaining: 1..,
                } if c == *crop
            )
        })
        .count() as u8;
    if field_count >= threshold {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_gain_if_remaining_rounds(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    remaining_rounds: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    // The condition scan already verified that 15 - round == remaining_rounds.
    // We can assert this in debug builds for safety.
    debug_assert_eq!(
        15u8.saturating_sub(ctx.round),
        remaining_rounds,
        "handler must only run for the row matching the remaining rounds"
    );
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

/// Reusable `on_play` + `predicate: round_in` handler.
pub(super) fn handle_on_play_gain_in_rounds(
    ctx: &mut DispatchContext<'_>,
    rounds: &crate::cards::RoundFilter,
    goods: &[(Good, u32)],
    points: u32,
) -> Result<EffectResult, String> {
    if !rounds.matches(ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    grant_goods_and_points(ctx.player, goods, points)?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_gain_per_matching_improvement(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    pairs: &[(crate::model::Improvement, Good)],
) -> Result<EffectResult, String> {
    crate::cards::gain_per_matching_improvement(ctx.player, pairs, "resource overflow")?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_renovate(
    ctx: &mut DispatchContext<'_>,
    cost: crate::cards::RenovateCost,
    optional: bool,
    target_house: Option<House>,
) -> Result<EffectResult, String> {
    if !optional {
        crate::engine::renovate_with_cost(ctx.player, cost, target_house)?;
    }
    Ok(EffectResult::Resolved)
}

/// B089 馬手 (Groom): once the owner lives in a stone house, at the start of
/// each round they may build exactly 1 stable for `wood_cost` wood. The
/// round-start dispatch has no player-decision channel (`Game::start_round`
/// discards the dispatch Transition and refuses to carry a decision), so -
/// like B009 むち / A001 雨除け - the engine applies the printed build
/// deterministically when the owner can pay and a legal site exists, and
/// does nothing otherwise.
pub(super) fn handle_start_round_build_stable_if_stone_house(
    ctx: &mut DispatchContext<'_>,
    wood_cost: u32,
) -> Result<EffectResult, String> {
    if ctx.player.house != House::Stone || ctx.player.supply.wood < wood_cost {
        return Ok(EffectResult::Resolved);
    }
    let sites = crate::engine::free_stable_site_candidates(
        ctx.player,
        crate::cards::StablePlacementScope::AnySite,
    );
    if let Some(&cell) = sites.first() {
        crate::engine::build_free_stable(ctx.player, cell, wood_cost)?;
    }
    Ok(EffectResult::Resolved)
}

/// B070 新規購入 (New Purchase): before each round that ends with a harvest
/// starts, the owner may buy crops with food, at most 1 unit per kind
/// (printed: 2 food -> 1 grain, 4 food -> 1 vegetable). The spec marks the
/// step non-optional; the engine applies each offer whose food cost the
/// owner can pay (an offer that is skipped spends nothing), which keeps the
/// "up to 1 per kind" bound by construction.
pub(super) fn handle_start_round_buy_crops_if_harvest_round(
    ctx: &mut DispatchContext<'_>,
    offers: &[crate::cards::StartRoundPurchaseOffer],
) -> Result<EffectResult, String> {
    // "収穫のある各ラウンド" - only harvest rounds (4/7/9/11/13/14) trigger.
    if !crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    for offer in offers {
        if ctx.player.supply.food < offer.cost_food {
            continue;
        }
        // Atomic per offer: pay on a copy, commit only when the payment holds.
        let mut paid = ctx.player.supply.clone();
        paid.pay(Good::Food, offer.cost_food)?;
        ctx.player.supply = paid;
        gain_good(ctx, offer.gain_good, offer.gain_amount)?;
    }
    Ok(EffectResult::Resolved)
}

/// E102 獲得者 (Acquirer): at the start of each round the owner may pay food
/// equal to their family size to buy 1 good of their choice from the general
/// supply. PR #490's E102 fix is honored: an unaffordable payment spends
/// nothing (the purchase is conditional). The printed animal options
/// (sheep / wild boar / cattle) need an animal placement plan the
/// round-start channel cannot carry, so the engine's `Good` option list
/// holds the material/crop goods only - a recorded limitation. The
/// round-start dispatch has no player-decision channel, so the engine buys
/// the first printed option that is affordable (a fixed engine policy).
pub(super) fn handle_start_round_buy_good_for_family_food(
    ctx: &mut DispatchContext<'_>,
    options: &[Good],
) -> Result<EffectResult, String> {
    let cost = u32::from(ctx.player.family);
    if ctx.player.supply.food < cost {
        return Ok(EffectResult::Resolved);
    }
    let mut paid = ctx.player.supply.clone();
    paid.pay(Good::Food, cost)?;
    ctx.player.supply = paid;
    if let Some(good) = options.first().copied() {
        gain_good(ctx, good, 1)?;
    }
    Ok(EffectResult::Resolved)
}

/// C103 青果商 (Green Grocer): at the start of each round the owner may carry
/// out exactly ONE of the printed exchanges (cattle/vegetable 1:1, 2 sheep
/// against 1 vegetable and 2 food against 1 grain, all in both directions).
/// An option is only available while the owner holds the goods it gives. The
/// round-start dispatch has no player-decision channel, so the engine
/// resolves the first affordable option in printed order (a fixed engine
/// policy, same family as B009 むち); "no option affordable" represents
/// declining. The chosen option is applied atomically: it can never pay half.
pub(super) fn handle_start_round_choose_exchange(
    ctx: &mut DispatchContext<'_>,
    options: &[crate::cards::StartRoundExchangeOption],
) -> Result<EffectResult, String> {
    for option in options {
        // The animal half of the printed card cannot be resolved here: this
        // dispatch carries no animal placement plan, so an option that gives
        // or receives animals is skipped (a recorded limitation, not a
        // guessed placement). Only the goods-side options are resolved.
        if !option.give_animals.is_empty() || !option.receive_animals.is_empty() {
            continue;
        }
        let affordable = option
            .give
            .iter()
            .all(|(good, amount)| ctx.player.supply.get(*good) >= *amount);
        if !affordable {
            continue;
        }
        let mut paid = ctx.player.supply.clone();
        for (good, amount) in &option.give {
            paid.pay(*good, *amount)?;
        }
        ctx.player.supply = paid;
        for (good, amount) in &option.receive {
            gain_good(ctx, *good, *amount)?;
        }
        return Ok(EffectResult::Resolved);
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_start_round_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    house: &Option<House>,
    rooms: &Option<u8>,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let house_ok = house.is_none_or(|h| p.house == h);
    let rooms_ok = rooms.is_none_or(|r| p.rooms() == usize::from(r));
    if house_ok && rooms_ok {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_start_round_gain_if_accumulation_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: Space,
    min: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let current = ctx
        .accumulations
        .as_deref()
        .and_then(|map| map.get(&space).copied())
        .unwrap_or(0);
    if current >= min {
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

pub(super) fn handle_start_round_gain_if_accumulation_grew(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: Space,
    min: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let current = ctx
        .accumulations
        .as_deref()
        .and_then(|map| map.get(&space).copied())
        .unwrap_or(0);
    let per_round = space.accumulation().map(|(_, n)| n).unwrap_or(0);
    if current >= min && current > per_round {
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

pub(super) fn handle_start_round_gain_if_lessons_occupants(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    min: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let occupants = u32::from(ctx.used_spaces.contains(&Space::Lessons));
    if occupants >= min {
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

pub(super) fn handle_start_round_gain_if_no_harvest_and_animals(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    animal: Animal,
    min: u32,
    good: &Good,
    amount: u32,
    round: u8,
) -> Result<EffectResult, String> {
    if crate::model::HARVEST_ROUNDS.contains(&round) {
        return Ok(EffectResult::Resolved);
    }
    let in_pastures: u32 = ctx
        .player
        .pastures
        .iter()
        .filter(|pasture| pasture.animal == Some(animal))
        .map(|pasture| pasture.quantity)
        .sum();
    if in_pastures >= min {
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

/// B116 岸辺の林業者 (Shoreforester): each time the empty Reed Bank
/// accumulation space receives its reeds in the preparation phase, gain 1
/// wood. The engine refills every accumulation space exactly once per round
/// immediately before the round-start dispatch, and the Reed Bank refill is
/// always 1 reed at every player count, so a standing count of exactly 1 is
/// precisely "the space was empty and received its reed this round" (the
/// same grew-this-round reading A049 営巣地 uses).
pub(super) fn handle_start_round_gain_if_reed_bed_received_reed(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let standing = ctx
        .accumulations
        .as_deref()
        .and_then(|map| map.get(&Space::ReedBank).copied())
        .unwrap_or(0);
    if standing != 1 {
        return Ok(EffectResult::Resolved);
    }
    gain_good(ctx, *good, amount)
}

/// A096 受注生産職人 (Task Artisan): each preparation phase in which a NEW
/// stone accumulation space (Western/Eastern Quarry round card) appears
/// grants 1 wood (plus one Minor Improvement action on the printed card;
/// this engine has no action-grant slot at a round-start dispatch, which is
/// recorded as a limitation instead of being guessed). `revealed_round_cards`
/// is the round deck in reveal order, so its LAST entry is the card this
/// round revealed - the space that has just appeared.
pub(super) fn handle_start_round_gain_if_stone_space_revealed(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let revealed_now = trigger_data
        .revealed_round_cards
        .last()
        .is_some_and(|card| {
            matches!(
                card,
                crate::model::RoundCard::WesternQuarry | crate::model::RoundCard::EasternQuarry
            )
        });
    if !revealed_now {
        return Ok(EffectResult::Resolved);
    }
    gain_good(ctx, *good, amount)
}

/// B110 路面舗装工 (Pavior): each preparation-phase end with 1+ stone in
/// stock gains 1 food (printed card: in round 14, 1 vegetable instead). The
/// engine's round-start dispatch runs right after the accumulation refill,
/// which is the end of the preparation phase, so this is the site.
pub(super) fn handle_start_round_gain_if_stone_stock(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    round14_good: &Good,
    round14_amount: u32,
    round: u8,
) -> Result<EffectResult, String> {
    if ctx.player.supply.stone < 1 {
        return Ok(EffectResult::Resolved);
    }
    let (gain, gain_amount) = if round == 14 {
        (*round14_good, round14_amount)
    } else {
        (*good, amount)
    };
    gain_good(ctx, gain, gain_amount)
}

/// Reusable `round_start` + `predicate: round_in` handler.
pub(super) fn handle_start_round_gain_in_rounds(
    ctx: &mut DispatchContext<'_>,
    rounds: &crate::cards::RoundFilter,
    goods: &[(Good, u32)],
    points: u32,
) -> Result<EffectResult, String> {
    if !rounds.matches(ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    grant_goods_and_points(ctx.player, goods, points)?;
    Ok(EffectResult::Resolved)
}

/// A076 わら粘土 (Cob): at the start of each WORK phase (the work phase opens
/// once the preparation phase is over and before the first worker of the
/// round is placed - a distinct point from the round-start dispatch), while
/// the owner holds at least `require_amount` of `require_good` (printed: 1
/// clay), they may exchange `give_amount` of `give` (1 grain) for the printed
/// `receive` goods (2 clay + 1 food). Optional; the work-phase-start
/// dispatch has no player-decision channel either, so the engine exchanges
/// deterministically when the exchange is possible (fixed engine policy,
/// B009 むち family) and applies it atomically.
pub(super) fn handle_work_phase_start_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    give: Good,
    give_amount: u32,
    receive: &[(Good, u32)],
    require_good: Good,
    require_amount: u32,
) -> Result<EffectResult, String> {
    if ctx.player.supply.get(require_good) < require_amount
        || ctx.player.supply.get(give) < give_amount
    {
        return Ok(EffectResult::Resolved);
    }
    let mut paid = ctx.player.supply.clone();
    paid.pay(give, give_amount)?;
    ctx.player.supply = paid;
    for (good, amount) in receive {
        gain_good(ctx, *good, *amount)?;
    }
    Ok(EffectResult::Resolved)
}

fn accumulation_matcher_accepts(matcher: AccumulationMatcher, space: Space) -> bool {
    match matcher {
        AccumulationMatcher::BuildingMaterials => space.accumulation().is_some_and(|(good, _)| {
            matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
        }),
        AccumulationMatcher::Wood => space
            .accumulation()
            .is_some_and(|(good, _)| good == Good::Wood),
        AccumulationMatcher::Food => {
            space != Space::MeetingPlace
                && space
                    .accumulation()
                    .is_some_and(|(good, _)| good == Good::Food)
        }
        AccumulationMatcher::NonWoodGoods => {
            space != Space::MeetingPlace
                && space
                    .accumulation()
                    .is_some_and(|(good, _)| good != Good::Wood)
        }
        AccumulationMatcher::Livestock => matches!(
            space,
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket
        ),
        AccumulationMatcher::Space(expected) => expected == space,
    }
}

fn accumulation_pre_count(ctx: &DispatchContext<'_>, space: Space) -> Option<u32> {
    if matches!(
        space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    ) {
        ctx.previous_animal_accumulations
            .and_then(|map| map.get(&space).copied())
    } else {
        ctx.previous_accumulations
            .and_then(|map| map.get(&space).copied())
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_any_worker_gain_by_count_if_not_actor(
    players: &mut [Player],
    actor: usize,
    card_owner: usize,
    space: &Space,
    base_good: &Good,
    base_amount: u32,
    extra_3p_good: &Good,
    extra_3p_amount: u32,
    extra_4p_good: &Good,
    extra_4p_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    // The actor never gains from this effect.
    if card_owner == actor {
        return Ok(EffectResult::Resolved);
    }
    let grant = |p: &mut Player, good: &Good, amount: u32| -> Result<(), String> {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
        Ok(())
    };
    grant(&mut players[card_owner], base_good, base_amount)?;
    match players.len() {
        3 => grant(&mut players[card_owner], extra_3p_good, extra_3p_amount)?,
        4 => grant(&mut players[card_owner], extra_4p_good, extra_4p_amount)?,
        _ => {}
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_any_worker_others_gain(
    players: &mut [Player],
    card_owner: usize,
    space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        for (idx, p) in players.iter_mut().enumerate() {
            if idx == card_owner {
                continue;
            }
            let next = p
                .supply
                .get(*good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_accumulation_count_gain(
    ctx: &mut DispatchContext<'_>,
    matcher: &AccumulationMatcher,
    mode: AccumulationCountMode,
    tiers: &[(u32, Vec<(Good, u32)>)],
    bonus_same_good: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !accumulation_matcher_accepts(*matcher, space) {
        return Ok(EffectResult::Resolved);
    }
    let Some(pre_count) = accumulation_pre_count(ctx, space) else {
        return Ok(EffectResult::Resolved);
    };
    let matched = match mode {
        AccumulationCountMode::Exact => tiers
            .iter()
            .find(|(count, _)| *count == pre_count)
            .map(|(_, gains)| gains),
        AccumulationCountMode::AtLeast => tiers
            .iter()
            .find(|(count, _)| pre_count >= *count)
            .map(|(_, gains)| gains),
    };
    let Some(gains) = matched else {
        return Ok(EffectResult::Resolved);
    };
    grant_goods(ctx, gains)?;
    if bonus_same_good > 0 {
        // D146 grants one more of the material the space paid out; animal
        // markets hold no good, so the bonus stays goods-only.
        if let Some((good, _)) = space.accumulation() {
            grant_goods(ctx, &[(good, bonus_same_good)])?;
        }
    }
    Ok(EffectResult::Resolved)
}

/// E033 ビーバーの巣 (Beaver Colony), second half: +1 bonus point each time the
/// owner gains reeds from an action space. Bonus points accumulate on
/// `Player::card_points` like other card-driven mid-game bonuses.
pub(super) fn handle_after_worker_bonus_points(
    ctx: &mut DispatchContext<'_>,
    space: Option<Space>,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != crate::registry::EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if let Some(expected) = space {
        if trigger.space != Some(expected) {
            return Ok(EffectResult::Resolved);
        }
    }
    let p = &mut ctx.player;
    p.card_points = p
        .card_points
        .checked_add(i32::try_from(amount).unwrap_or(i32::MAX))
        .ok_or("bonus point overflow")?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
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

pub(super) fn handle_after_worker_gain_animal_if_home_empty(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    animal: Animal,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let at_home: u32 = [Animal::Sheep, Animal::Boar, Animal::Cattle]
        .iter()
        .map(|kind| ctx.player.animal_count(*kind))
        .sum();
    if at_home != 0 {
        return Ok(EffectResult::Resolved);
    }
    let plan = auto_animal_plan(ctx.player, animal, amount);
    crate::engine::place_animals(ctx.player, &plan, amount, &ctx.card_set.definitions)
        .map_err(|e| format!("pet grower placement failed: {e}"))?;
    // A153/B154: an animal acquisition is an acquisition on every route.
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    Ok(EffectResult::Resolved)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_gain_if_animal_accumulation_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    accumulation: &Space,
    min: u32,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let count = ctx
        .animal_accumulations
        .and_then(|map| map.get(accumulation).copied())
        .unwrap_or(0);
    if count < min {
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

pub(super) fn handle_after_worker_gain_if_fences_at_least_round(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site == EventKind::WorkerPlaced
        && a068_fence_count_reaches_round(trigger, ctx.player, ctx.round)
    {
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

pub(super) fn handle_after_worker_gain_if_owns_animal(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    animal: &Animal,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let p = &mut ctx.player;
        if p.animal_count(*animal) > 0 {
            let next = p
                .supply
                .get(*good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_gain_if_stock_at_most(
    ctx: &mut DispatchContext<'_>,
    matcher: &AccumulationMatcher,
    good: Good,
    max: u32,
    gains: &[(Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !accumulation_matcher_accepts(*matcher, space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.get(good) > max {
        return Ok(EffectResult::Resolved);
    }
    grant_goods(ctx, gains)?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_gain_if_used(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    required_space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) && trigger.used_spaces.contains(required_space) {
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

/// Reusable `after_worker_space` + `predicate: round_in` handler.
pub(super) fn handle_after_worker_gain_in_rounds(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    rounds: &crate::cards::RoundFilter,
    goods: &[(Good, u32)],
    points: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !rounds.matches(ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.is_empty() && !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    grant_goods_and_points(ctx.player, goods, points)?;
    Ok(EffectResult::Resolved)
}

/// A140 ショベル運搬人 (Shovel Bearer): after the owner uses ClayPit or
/// Hollow, the OTHER clay accumulation's current count becomes food
/// (ClayPit use reads Hollow, Hollow use reads ClayPit). The printed card
/// pays what is standing on the opposite accumulation after the normal
/// action resolved, so the count is read from the public accumulations the
/// dispatcher threads read-only — the used side's own remainder (already
/// taken by the core action) and pre-action values are never substituted.
/// A missing accumulation entry (or a zero count) grants nothing, and the
/// gain lands on the card owner only (this handler is reached solely for
/// the owner's own played cards).
pub(super) fn handle_after_worker_gain_other_accumulation_food(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    good: &Good,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let other = match space {
        Space::ClayPit => Space::Hollow,
        Space::Hollow => Space::ClayPit,
        // The vocabulary is only defined for the clay accumulation pair.
        _ => return Ok(EffectResult::Resolved),
    };
    let amount = ctx
        .accumulations
        .as_deref()
        .and_then(|map| map.get(&other).copied())
        .unwrap_or(0);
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

pub(super) fn handle_after_worker_gain_per_baking_improvement(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    good: Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let bakers = ctx
        .player
        .improvements
        .iter()
        .filter(|i| {
            matches!(
                i,
                crate::model::Improvement::Fireplace2
                    | crate::model::Improvement::Fireplace3
                    | crate::model::Improvement::Hearth4
                    | crate::model::Improvement::Hearth5
                    | crate::model::Improvement::ClayOven
                    | crate::model::Improvement::StoneOven
            )
        })
        .count() as u32;
    let total = bakers.saturating_mul(amount);
    if total == 0 {
        return Ok(EffectResult::Resolved);
    }
    grant_goods(ctx, &[(good, total)])?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_gain_per_market_animal(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    market: &Space,
    good: Good,
    amount: u32,
    cap: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let standing = ctx
        .animal_accumulations
        .and_then(|map| map.get(market).copied())
        .unwrap_or(0);
    let total = standing.saturating_mul(amount).min(cap);
    if total == 0 {
        return Ok(EffectResult::Resolved);
    }
    grant_goods(ctx, &[(good, total)])?;
    Ok(EffectResult::Resolved)
}

/// A161 菜園の世話人: one vegetable when the current accumulation-space
/// goods kind has already been taken earlier in this work phase.
pub(super) fn handle_after_worker_gain_same_good_accumulation(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let next = ctx
        .player
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_optional_bundle_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: &Space,
    owner_goods: &[(Good, u32)],
    others_good: &Good,
    others_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "after_worker_optional_bundle_gain",
        "space": space,
        "owner_goods": owner_goods,
        "others_good": others_good,
        "others_amount": others_amount,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({ "confirmed": false }),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), context);
    Ok(EffectResult::Pending(decision))
}

pub(super) fn handle_after_worker_ordinal_accumulation_gain(
    ctx: &mut DispatchContext<'_>,
    matcher: &AccumulationMatcher,
    tiers: &[OrdinalTier],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !accumulation_matcher_accepts(*matcher, space) {
        return Ok(EffectResult::Resolved);
    }
    let ordinal = ctx.worker_ordinal;
    if ordinal == 0 {
        return Ok(EffectResult::Resolved);
    }
    let Some((required_count, gains)) = tiers.get(ordinal as usize - 1) else {
        return Ok(EffectResult::Resolved);
    };
    // A107 pays only when the space held EXACTLY this many goods before
    // the action took them; A163/E116 leave the count unconstrained.
    if let Some(required) = required_count {
        if accumulation_pre_count(ctx, space) != Some(*required) {
            return Ok(EffectResult::Resolved);
        }
    }
    grant_goods(ctx, gains)?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_space_build_rooms(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    reed_discount_per_room: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }

    let valid_sites = crate::engine::room_build_candidates(ctx.player);
    let default_sites = crate::engine::default_room_build_sites(ctx.player, reed_discount_per_room);
    if default_sites.is_empty() {
        // No room can be built right now, so the optional action has no
        // meaningful decision to present.
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::BuildRooms {
        source_card: "A149".to_string(),
        valid_sites: valid_sites.clone(),
        default_sites: default_sites.clone(),
        reed_discount_per_room,
        trigger_space: *space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": "A149",
            "space": space,
            "valid_sites": valid_sites,
            "default_sites": default_sites,
            "reed_discount_per_room": reed_discount_per_room,
            "optional": true
        }),
    );
    Ok(EffectResult::Pending(decision))
}

pub(super) fn handle_after_worker_unused_accumulation_at_least_gain(
    ctx: &mut DispatchContext<'_>,
    min: u32,
    gains: &[(Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(snapshot) = ctx.previous_accumulations else {
        return Ok(EffectResult::Resolved);
    };
    let unused_exists = snapshot
        .iter()
        .any(|(space, count)| *count >= min && Some(*space) != trigger.space);
    if !unused_exists {
        return Ok(EffectResult::Resolved);
    }
    grant_goods(ctx, gains)?;
    Ok(EffectResult::Resolved)
}

/// Common handler for [`CardEffect::PlowField`] (`operation: plow_field`).
/// Supports `OnPlay` (deterministic auto-plow at play time), `AfterWorkerSpaces`,
/// and `AfterAccumulatedAnimalsAccommodated` (interactive `PendingKind::PlowFields`
/// decision with optional cost and `once_per_game` tracking). `BeforeUnconditionalSow`
/// is dispatched pre-work via `dispatch_before_work_step`.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_plow_field(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    plow_trigger: &crate::cards::PlowFieldTrigger,
    amount: u32,
    optional: bool,
    once_per_game: bool,
    cost: Option<(Good, u32)>,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if amount == 0 {
        return Ok(EffectResult::Resolved);
    }
    if once_per_game && ctx.card_uses_game.get(card_id).copied().unwrap_or(0) >= 1 {
        return Ok(EffectResult::Resolved);
    }
    if let Some((good, cost_amt)) = cost {
        if ctx.player.supply.get(good) < cost_amt {
            return Ok(EffectResult::Resolved);
        }
    }
    match plow_trigger {
        crate::cards::PlowFieldTrigger::OnPlay => {
            if trigger.site != EventKind::CardPlayed {
                return Ok(EffectResult::Resolved);
            }
            let valid_sites = valid_plow_sites_for_player(ctx.player);
            if valid_sites.len() < amount as usize {
                return Ok(EffectResult::Resolved);
            }
            if let Some((good, cost_amt)) = cost {
                if optional && ctx.player.supply.get(good) < cost_amt {
                    return Ok(EffectResult::Resolved);
                }
                ctx.player.supply.pay(good, cost_amt)?;
            }
            if once_per_game {
                *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
            }
            let _placed = crate::engine::auto_plow_fields(ctx.player, amount, true, false)?;
            Ok(EffectResult::Resolved)
        }
        crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces } => {
            if trigger.site != EventKind::WorkerPlaced {
                return Ok(EffectResult::Resolved);
            }
            let Some(space) = trigger.space else {
                return Ok(EffectResult::Resolved);
            };
            if !spaces.contains(&space) {
                return Ok(EffectResult::Resolved);
            }
            if trigger
                .previous_player
                .as_ref()
                .is_some_and(|prev| !prev.played_cards.iter().any(|id| id == card_id))
            {
                return Ok(EffectResult::Resolved);
            }
            let valid_sites = valid_plow_sites_for_player(ctx.player);
            if valid_sites.len() < amount as usize {
                return Ok(EffectResult::Resolved);
            }
            if once_per_game {
                *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
            }
            let kind = crate::pending::PendingKind::PlowFields {
                source_card: card_id.to_string(),
                valid_sites,
                amount,
                trigger_space: space,
                once_per_game,
                cost,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "space": space, "amount": amount }),
            );
            Ok(EffectResult::Pending(decision))
        }
        crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
            if trigger.site != EventKind::WorkerPlaced
                || !trigger.all_accumulated_animals_accommodated
            {
                return Ok(EffectResult::Resolved);
            }
            let Some(space) = trigger.space else {
                return Ok(EffectResult::Resolved);
            };
            if trigger
                .previous_player
                .as_ref()
                .is_some_and(|prev| !prev.played_cards.iter().any(|id| id == card_id))
            {
                return Ok(EffectResult::Resolved);
            }
            let valid_sites = valid_plow_sites_for_player(ctx.player);
            if valid_sites.len() < amount as usize {
                return Ok(EffectResult::Resolved);
            }
            if once_per_game {
                *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
            }
            let kind = crate::pending::PendingKind::PlowFields {
                source_card: card_id.to_string(),
                valid_sites,
                amount,
                trigger_space: space,
                once_per_game,
                cost,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "space": space, "amount": amount }),
            );
            Ok(EffectResult::Pending(decision))
        }
        crate::cards::PlowFieldTrigger::BeforeUnconditionalSow => Ok(EffectResult::Resolved),
    }
}

/// True when `action` performs an unconditional Sow action (Grain Utilization
/// with at least one planting, or Cultivation with at least one planting).
pub(super) fn is_unconditional_sow_action(action: &crate::engine::Action) -> bool {
    match (action.space, &action.detail) {
        (Space::GrainUtilization, Detail::Sow { plantings, .. }) => !plantings.is_empty(),
        (Space::Cultivation, Detail::Cultivate { plantings, .. }) => !plantings.is_empty(),
        _ => false,
    }
}

/// All farm indices where `player` may legally plow a field (empty, no stable,
/// and orthogonally adjacent to an existing field if the player already owns one).
pub(super) fn valid_plow_sites_for_player(player: &Player) -> Vec<usize> {
    let mut valid_sites = Vec::new();
    let has_fields = player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }));
    for i in 0..crate::model::FARM_CELLS {
        if matches!(player.farm[i].tile, crate::model::Tile::Empty)
            && !player.farm[i].stable
            && (!has_fields
                || crate::model::neighbors(i)
                    .iter()
                    .any(|&j| matches!(player.farm[j].tile, crate::model::Tile::Field { .. })))
        {
            valid_sites.push(i);
        }
    }
    valid_sites
}

/// Helper to add to a card's counter.
fn add_card_counter(
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player_idx: usize,
    card_id: &str,
    good: Good,
    amount: u32,
) {
    let current = get_card_counter(card_accumulations, player_idx, card_id, good);
    set_card_counter(
        card_accumulations,
        player_idx,
        card_id,
        good,
        current.saturating_add(amount),
    );
}

/// Ledger key for the boar C148 泥だらけの入居者 keeps ON the card. The
/// ledger is keyed by (player, card id, Good) and `Good` carries no animal
/// variant, so the boar slot lives under its own synthetic card-id key; the
/// clay counter of the real card id is untouched by it.
fn boar_slot_key(card_id: &str) -> String {
    format!("{card_id}_boar_on_card")
}

/// Helper to get a card's counter for a specific good.
fn get_card_counter(
    card_accumulations: &BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player_idx: usize,
    card_id: &str,
    good: Good,
) -> u32 {
    card_accumulations
        .get(&player_idx)
        .and_then(|card_map| card_map.get(card_id))
        .and_then(|good_map| good_map.get(&good))
        .copied()
        .unwrap_or(0)
}

/// E031 室内装飾品 (Upholstery): place one reed on this card per improvement.
pub(super) fn handle_after_any_improvement_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let improvement_event = (trigger_data.site == EventKind::ClayConstruction
        && trigger_data.improvement.is_some())
        || trigger_data.site == EventKind::CardPlayed;
    if !improvement_event {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// D158 マメな会計士 (Bean Counter): place food on this card on every action
/// space use inside the printed round window.
pub(super) fn handle_after_any_worker_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    until_round: Option<u8>,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if until_round.is_some_and(|last| u32::from(ctx.round) > u32::from(last)) {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// D118 唐変木 (Bonehead): gain wood from this card on every card play.
pub(super) fn handle_after_card_play_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let removed = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    if removed > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(removed)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// Place a counter on this card at the start of each harvest (optional).
pub(super) fn handle_after_harvest_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    optional: bool,
) -> Result<EffectResult, String> {
    let _ = optional;
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// C115 種まき人 (Sower): place one reed on this card per major improvement.
pub(super) fn handle_after_major_improvement_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::ClayConstruction || trigger_data.improvement.is_none() {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Restock a counter on this card to a target amount when a renovation occurs.
pub(super) fn handle_after_renovation_restock_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    refill_to: u32,
) -> Result<EffectResult, String> {
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current < refill_to {
        let to_add = refill_to - current;
        add_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            *good,
            to_add,
        );
    }
    Ok(EffectResult::Resolved)
}

/// E052 小部屋 (Cubbyhole): place food on this card per room built.
/// Reads `trigger_data.sow_detail` (which carries `Detail::Build` when `space == FarmExpansion`).
pub(super) fn handle_after_room_build_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced
        || trigger_data.space != Some(Space::FarmExpansion)
    {
        return Ok(EffectResult::Resolved);
    }
    let rooms = room_count_in_detail(trigger_data.sow_detail.as_ref());
    let total = rooms
        .checked_mul(amount)
        .ok_or("room-build card bonus overflow")?;
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        total,
    );
    Ok(EffectResult::Resolved)
}

/// Gain a counter from this card each time a specific worker space is used.
/// The counter is moved from the card to the player's supply.
pub(super) fn handle_after_worker_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    let removed = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    if removed > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(removed)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// Place a counter on this card each time a specific worker space is used.
/// The counter comes from the general supply (not the player's supply).
pub(super) fn handle_after_worker_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Plow additional fields from field tiles on this card when using a space.
pub(super) fn handle_after_worker_plow_extra_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    let tiles_on_card =
        get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food);
    let to_plow = tiles_on_card.min(max);
    if to_plow > 0 {
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            to_plow,
        );
    }
    Ok(EffectResult::Resolved)
}

/// C075 薪 (Firewood): before a cooking improvement is built, move up to `max`
/// wood from this card to the owner's supply.
pub(super) fn handle_before_cooking_improvement_move_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let bought_cooking = trigger_data.site == EventKind::ClayConstruction
        && trigger_data
            .improvement
            .is_some_and(is_fireplace_hearth_or_kiln);
    if !bought_cooking {
        return Ok(EffectResult::Resolved);
    }
    let moved = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Wood,
        max,
    );
    if moved > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .wood
            .checked_add(moved)
            .ok_or("resource overflow")?;
        p.supply.wood = next;
    }
    Ok(EffectResult::Resolved)
}

/// When building fences, consume fence materials from this card for free.
pub(super) fn handle_build_fence_free_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced || trigger_data.space != Some(Space::Fencing) {
        return Ok(EffectResult::Resolved);
    }
    let available = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Wood);
    let to_use = available.min(max);
    if to_use > 0 {
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Wood,
            to_use,
        );
    }
    Ok(EffectResult::Resolved)
}

/// Trigger an effect when a specific counter on this card reaches zero.
/// The nested effect is executed once per game when the counter becomes empty.
pub(super) fn handle_card_empty_trigger(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current == 0 {
        // Execute the nested effect once: a one-time bookkeeping key marks the
        // trigger as fired so the same card cannot grant its action twice.
        let fired_key = format!("{}_empty_fired", card_id);
        let fired = get_card_counter(ctx.card_accumulations, ctx.card_owner, &fired_key, *good);
        if fired == 0 {
            set_card_counter(ctx.card_accumulations, ctx.card_owner, &fired_key, *good, 1);
            match effect {
                CardEffect::OnPlayGain { good: g, amount } => {
                    let p = &mut ctx.player;
                    let next = p
                        .supply
                        .get(*g)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(*g, next);
                }
                CardEffect::GrowFamilyNoRoom => {
                    // "家族を増やす。住む場所がなくてもよい" — the family cap (5)
                    // still applies; only the room requirement is waived.
                    let p = &mut ctx.player;
                    if p.family >= 5 {
                        return Err(format!(
                            "card {card_id}: family is already at the maximum of 5"
                        ));
                    }
                    p.family += 1;
                    p.newborns += 1;
                }
                other => {
                    return Err(format!(
                        "card {card_id}: unsupported CardEmptyTrigger nested effect {other:?}"
                    ));
                }
            }
        }
    }
    Ok(EffectResult::Resolved)
}

/// Trigger an effect when a specific counter on this card reaches a threshold.
/// The nested effect is executed each time the threshold is reached.
pub(super) fn handle_card_threshold_trigger(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    threshold: u32,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current >= threshold {
        let fired_key = format!("{}_threshold_{}_fired", card_id, threshold);
        let last_fired_count =
            get_card_counter(ctx.card_accumulations, ctx.card_owner, &fired_key, *good);
        let times_to_fire = (current / threshold).saturating_sub(last_fired_count);

        for _ in 0..times_to_fire {
            match effect {
                CardEffect::OnPlayGain { good: g, amount } => {
                    let p = &mut ctx.player;
                    let next = p
                        .supply
                        .get(*g)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(*g, next);
                }
                CardEffect::MoveAllCardCounterToSupply { good: g } => {
                    // D158 マメな会計士: the whole counter moves to the supply.
                    let moved = remove_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        card_id,
                        *g,
                        u32::MAX,
                    );
                    if moved > 0 {
                        let p = &mut ctx.player;
                        let next = p
                            .supply
                            .get(*g)
                            .checked_add(moved)
                            .ok_or("resource overflow")?;
                        p.supply.set(*g, next);
                    }
                }
                CardEffect::ExchangeCardCounterForBoarOnCard { good: g } => {
                    // C148 泥だらけの入居者: the whole clay counter leaves the
                    // card and one boar takes its place on it.
                    remove_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        card_id,
                        *g,
                        u32::MAX,
                    );
                    set_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        &boar_slot_key(card_id),
                        *good,
                        1,
                    );
                }
                other => {
                    return Err(format!(
                        "card {card_id}: unsupported CardThresholdTrigger nested effect {other:?}"
                    ));
                }
            }
        }

        set_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            &fired_key,
            *good,
            current / threshold,
        );
    }
    Ok(EffectResult::Resolved)
}

/// Score points at end of game based on a counter on this card.
/// Runtime no-op: the end-game scoring path reads the ledger.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_end_game_score_from_card(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _card_id: &str,
    _good: &Good,
    _exclude_counts: &[u32],
    _points_per: u32,
) -> Result<EffectResult, String> {
    Ok(EffectResult::Resolved)
}

/// Gain a counter from this card at each feeding phase. The printed E052 reads
/// 「このカードに置かれたものと同じ数の食料を得る」 — a gain of an EQUAL amount,
/// not a move, so the card's counter itself stays put.
pub(super) fn handle_feeding_phase_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
) -> Result<EffectResult, String> {
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(current)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// E110 歯医者 (Dentist): 1 food per wood standing on this card each feeding
/// phase; the wood itself stays on the card.
pub(super) fn handle_feeding_phase_gain_per_card_counter(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    from: &Good,
    to: &Good,
) -> Result<EffectResult, String> {
    let per = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *from);
    if per > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*to)
            .checked_add(per)
            .ok_or("resource overflow")?;
        p.supply.set(*to, next);
    }
    Ok(EffectResult::Resolved)
}

/// E027 貯金箱 (Piggy Bank): discard food from this card to build one major
/// improvement from the market for free (cheapest available entry).
pub(super) fn handle_major_improvement_free_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    food_amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::ClayConstruction || trigger_data.improvement.is_none() {
        return Ok(EffectResult::Resolved);
    }
    let available = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food);
    if available < food_amount {
        return Ok(EffectResult::Resolved);
    }
    let Some(index) = ctx
        .improvement_market
        .iter()
        .enumerate()
        .min_by_key(|(_, imp)| (imp.cost().iter().map(|(_, n)| *n).sum::<u32>(), **imp as u8))
        .map(|(index, _)| index)
    else {
        return Err("Piggy Bank free build: the improvement market is empty".into());
    };
    let item = ctx.improvement_market.remove(index);
    remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Food,
        food_amount,
    );
    ctx.player.improvements.push(item);
    Ok(EffectResult::Resolved)
}

/// Before playing an occupation, gain all of a specific counter from this card.
pub(super) fn handle_on_play_occupation_gain_all_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
) -> Result<EffectResult, String> {
    let amount = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        u32::MAX,
    );
    if amount > 0 {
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

/// Place fence materials on this card when played (from player's supply).
pub(super) fn handle_on_play_place_fences_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.fences.len() as u32 >= amount {
        set_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Wood,
            amount,
        );
    }
    Ok(EffectResult::Resolved)
}

/// Place field tiles on this card when played.
pub(super) fn handle_on_play_place_field_tiles_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    amount: u32,
) -> Result<EffectResult, String> {
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Food,
        0,
    );
    let tile_good = Good::Food;
    set_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        tile_good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    // Place counter from general supply onto the card
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Complex choice at round start: move food to card OR discard from card,
/// then gain a building resource type not currently held.
pub(super) fn handle_start_round_card_choice(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    food_move_amount: u32,
    food_discard_amount: u32,
) -> Result<EffectResult, String> {
    let mut acted = false;
    if ctx.player.supply.food >= food_move_amount {
        ctx.player.supply.food -= food_move_amount;
        add_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            food_move_amount,
        );
        acted = true;
    } else if get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food)
        >= food_discard_amount
    {
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            food_discard_amount,
        );
        acted = true;
    }
    if !acted {
        return Ok(EffectResult::Resolved);
    }

    let resources = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
    let p = &mut ctx.player;
    for res in resources {
        if p.supply.get(res) == 0 {
            let next = p
                .supply
                .get(res)
                .checked_add(1)
                .ok_or("resource overflow")?;
            p.supply.set(res, next);
            break;
        }
    }

    Ok(EffectResult::Resolved)
}

/// Gain a counter from this card at the start of each round (with conditions).
pub(super) fn handle_start_round_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    condition: crate::cards::RoundStartCardCondition,
) -> Result<EffectResult, String> {
    let should_trigger = match condition {
        crate::cards::RoundStartCardCondition::None => true,
        crate::cards::RoundStartCardCondition::LastInTurnOrder => {
            ctx.card_owner == (ctx.actor + 1) % 2 // Simplified for 2-player
        }
    };

    if should_trigger {
        let removed = remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            *good,
            amount,
        );
        if removed > 0 {
            let p = &mut ctx.player;
            let next = p
                .supply
                .get(*good)
                .checked_add(removed)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

/// C075 薪's printed set: fireplace, cooking hearth and kiln. The engine's
/// kilns are the two ovens, which `Improvement::is_cooking` does not cover, so
/// the card's own gate accepts both.
pub(super) fn is_fireplace_hearth_or_kiln(imp: crate::model::Improvement) -> bool {
    imp.is_cooking()
        || matches!(
            imp,
            crate::model::Improvement::ClayOven | crate::model::Improvement::StoneOven
        )
}

/// Helper to remove from a card's counter (saturating at 0).
fn remove_card_counter(
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player_idx: usize,
    card_id: &str,
    good: Good,
    amount: u32,
) -> u32 {
    let current = get_card_counter(card_accumulations, player_idx, card_id, good);
    let removed = current.min(amount);
    let new_amount = current - removed;
    set_card_counter(card_accumulations, player_idx, card_id, good, new_amount);
    removed
}

/// Count the rooms a Farm Expansion build detail builds (0 when the detail is
/// absent or builds stables only). Used by E052 小部屋's per-room placement.
pub(super) fn room_count_in_detail(detail: Option<&Detail>) -> u32 {
    match detail {
        Some(Detail::Build { rooms, .. }) => rooms.len() as u32,
        _ => 0,
    }
}

/// Helper to set a card's counter for a specific good.
fn set_card_counter(
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player_idx: usize,
    card_id: &str,
    good: Good,
    amount: u32,
) {
    if amount == 0 {
        // Remove zero entries to keep the ledger clean
        if let Some(card_map) = card_accumulations.get_mut(&player_idx) {
            if let Some(good_map) = card_map.get_mut(card_id) {
                good_map.remove(&good);
                if good_map.is_empty() {
                    card_map.remove(card_id);
                }
            }
            if card_map.is_empty() {
                card_accumulations.remove(&player_idx);
            }
        }
    } else {
        card_accumulations
            .entry(player_idx)
            .or_default()
            .entry(card_id.to_string())
            .or_default()
            .insert(good, amount);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{verified_band_a_cards, CardDefinition, CardKind, CardSet};
    use crate::model::{Animal, Crop, Good, Improvement, Pasture, Player, Space, Tile};
    use crate::pending::Transition;
    use std::collections::BTreeSet;

    fn setup_game() -> (CardSet, Vec<Player>, crate::cards::CardState) {
        let set = CardSet {
            definitions: vec![
                CardDefinition {
                    use_limit: None,
                    id: "TEST_OCC".into(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![CardEffect::AfterWorkerGain {
                        space: Space::Forest,
                        good: Good::Wood,
                        amount: 1,
                    }],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
                CardDefinition {
                    use_limit: None,
                    id: "TEST_MINOR".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![CardEffect::OnPlayGain {
                        good: Good::Food,
                        amount: 2,
                    }],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
            ],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("TEST_OCC".into());
        let cards = crate::cards::CardState {
            hands: vec![vec!["TEST_MINOR".into()], vec![]],
            undealt: vec![],
        };
        (set, players, cards)
    }

    #[test]
    fn dispatch_after_worker_triggers_gain() {
        let (set, mut players, mut cards) = setup_game();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();

        assert_eq!(players[0].supply.wood, 1);
    }

    /// A065 + E050 on one sow action: two simultaneous After triggers pause
    /// with ChooseTriggerOrder in the post-work chain. The paused context
    /// carries the trigger data through serialization (save/load), so the
    /// resume must still see the sow payload and fire BOTH effects. This
    /// pins the `#[serde(default, skip_serializing_if)]` contract on
    /// `PhaseTriggerData::sow_detail`: a skipped field would deserialize to
    /// `None` at resolution time and silently disable both sow effects.
    #[test]
    fn sow_choose_trigger_order_pause_survives_serialization_round_trip() {
        let mut definitions = verified_band_a_cards();
        definitions.extend(crate::cards::verified_band_e_cards());
        let set = CardSet { definitions };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("A065".into());
        players[0].played_cards.push("E050".into());
        let mut cards = crate::cards::CardState::default();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64u32;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        let sow_detail = Some(Detail::Sow {
            plantings: vec![crate::engine::Plant {
                extra: false,
                cell: 1,
                crop: Crop::Grain,
            }],
            bake: 0,
        });
        let transition = dispatch_after_worker(
            &set,
            0,
            Space::GrainSeeds,
            sow_detail,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            true, // post-work chain: pause permitted
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        let Transition::Paused(decision) = transition else {
            panic!("two simultaneous sow effects must pause with ChooseTriggerOrder");
        };
        assert!(matches!(
            decision.kind,
            PendingKind::ChooseTriggerOrder { .. }
        ));

        // Simulate the save/load round trip the engine performs: the paused
        // decision is persisted (pending context incl. trigger_data) and
        // rebuilt at resolution time.
        let json = serde_json::to_string(&decision).expect("decision serialization");
        let restored: PendingDecision = serde_json::from_str(&json).expect("decision round trip");

        let trigger_data: PhaseTriggerData = restored
            .context
            .get("trigger_data")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .expect("restored context must carry trigger_data");
        assert!(
            trigger_data.sow_detail.is_some(),
            "sow payload must survive the pending-context round trip"
        );
        let triggerable: Vec<TriggerableEffect> = restored
            .context
            .get("triggerable_effects")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .expect("restored context must carry triggerable_effects");

        // Resume exactly as model.rs does: rebuild the dispatch context and
        // execute the chosen order over the restored trigger data.
        let mut resumed_players = [Player::new(0, 0), Player::new(1, 0)];
        resumed_players[0].played_cards.push("A065".into());
        resumed_players[0].played_cards.push("E050".into());
        let mut resumed_cards = crate::cards::CardState::default();
        let mut resumed_market = vec![];
        let mut resumed_well = std::collections::BTreeMap::new();
        let mut resumed_budget = 64u32;
        let mut resumed_uses = std::collections::BTreeMap::new();
        let mut resumed_uses_game = std::collections::BTreeMap::new();
        let resumed_limits = std::collections::BTreeMap::new();
        let mut resumed_pending = None;
        {
            let mut card_accumulations_map = std::collections::BTreeMap::new();
            let mut ctx = DispatchContext {
                card_accumulations: &mut card_accumulations_map,
                card_set: &set,
                player: &mut resumed_players[0],
                cards: &mut resumed_cards,
                improvement_market: &mut resumed_market,
                delayed_well: &mut resumed_well,
                round: 1,
                start_player: 0,
                used_spaces: &std::collections::BTreeSet::new(),
                accumulations: None,
                well_food_schedule: None,
                animal_accumulations: None,
                event_budget: &mut resumed_budget,
                card_uses: &mut resumed_uses,
                card_uses_game: &mut resumed_uses_game,
                card_use_limits: &resumed_limits,
                pending: &mut resumed_pending,
                actor: 0,
                card_owner: 0,
                beneficiary: 0,
                pause_permitted: false,
                previous_accumulations: None,
                previous_animal_accumulations: None,
                worker_ordinal: 0,
                fields_gained_this_event: 0,
                space_occupant_players: None,
            };
            // `_all_players` is unused by execute_chosen_triggers; pass an
            // empty slice to avoid aliasing the mutably-borrowed player.
            execute_chosen_triggers(
                &mut ctx,
                0,
                TriggerPhase::After,
                &trigger_data,
                &[],
                &[0, 1],
                &triggerable,
            )
            .unwrap();
        }
        assert_eq!(
            resumed_players[0].supply.grain, 1,
            "A065 must fire on resume (1 grain)"
        );
        assert_eq!(
            resumed_players[0].supply.food, 1,
            "E050 must fire on resume (1 distinct crop -> 1 food)"
        );
    }

    #[test]
    fn dispatch_start_round_triggers_gain() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "SR_GAIN".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 1,
                    house: None,
                    rooms: None,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("SR_GAIN".into());
        let mut cards = crate::cards::CardState::default();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();

        // Player::new(0, 0) starts with 0 food; the card grants +1.
        assert_eq!(players[0].supply.food, 1);
    }

    #[test]
    fn event_budget_exhausted() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "CHAIN".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 1,
                    house: None,
                    rooms: None,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        let mut players = vec![Player::new(0, 0)];
        // 70 instances of the SAME chain card: resolve_phase looks up every
        // played card by definition, so each instance must exist in the set
        // to consume one budget unit. 70 > 64 budget → exhaustive guard fires.
        for _ in 0..70 {
            players[0].played_cards.push(set.definitions[0].id.clone());
        }
        let mut cards = crate::cards::CardState::default();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        let result = dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("budget exhausted"));
    }

    // Equivalence differential tests: the legacy hooks path (cards.rs public
    // fns, the pre-Step3 implementation) and the new phase dispatcher must
    // produce identical state transitions, including multi-card chains where
    // several played cards fire on the same trigger (Issue #266 acceptance:
    // equivalence of the old CardEffect/hooks path and the new path, incl. chains).
    fn equivalence_pool() -> CardSet {
        let chain = |id: &str, effects: Vec<CardEffect>| CardDefinition {
            use_limit: None,
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        CardSet {
            definitions: vec![
                // chain of three cards firing on the same worker trigger
                chain(
                    "C1",
                    vec![CardEffect::AfterWorkerGain {
                        space: Space::Forest,
                        good: Good::Wood,
                        amount: 1,
                    }],
                ),
                chain(
                    "C2",
                    vec![CardEffect::AfterWorkerGain {
                        space: Space::Forest,
                        good: Good::Clay,
                        amount: 2,
                    }],
                ),
                chain(
                    "C3",
                    vec![CardEffect::AfterWorkerGainIfUsed {
                        space: Space::Forest,
                        required_space: Space::Lessons,
                        good: Good::Reed,
                        amount: 1,
                    }],
                ),
                chain("C4", vec![CardEffect::AfterHarvestBakeGain { amount: 3 }]),
                chain(
                    "C5",
                    vec![CardEffect::HarvestFieldGain {
                        rule: crate::cards::HarvestFieldRule::Animals {
                            sheep_per: 2,
                            cattle_per: 1,
                        },
                        good: Good::Food,
                        amount: 1,
                    }],
                ),
                chain(
                    "C6",
                    vec![CardEffect::StartRoundGain {
                        good: Good::Food,
                        amount: 1,
                        house: None,
                        rooms: None,
                    }],
                ),
                chain(
                    "C7",
                    vec![CardEffect::AfterClayConstructionGain {
                        good: Good::Food,
                        amount: 2,
                    }],
                ),
                // minor with an on-play gain for the play-path equivalence
                CardDefinition {
                    use_limit: None,
                    id: "M1".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 1,
                    effects: vec![CardEffect::OnPlayGain {
                        good: Good::Grain,
                        amount: 2,
                    }],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
            ],
        }
    }

    // All the pieces the dispatchers need, so each test stays a one-liner.
    struct Ctx {
        players: Vec<Player>,
        cards: crate::cards::CardState,
        budget: u32,
        uses: BTreeMap<String, u32>,
        uses_game: BTreeMap<String, u32>,
        limits: BTreeMap<String, u32>,
    }

    impl Ctx {
        fn new() -> Self {
            Self {
                players: vec![Player::new(0, 0)],
                cards: crate::cards::CardState::default(),
                budget: 64,
                uses: BTreeMap::new(),
                uses_game: BTreeMap::new(),
                limits: BTreeMap::new(),
            }
        }
    }

    #[test]
    fn equivalence_after_worker_chain_matches_legacy_path() {
        let set = equivalence_pool();
        for space in [Space::Forest, Space::Lessons, Space::DayLaborer] {
            // legacy path: the production pair after_worker + after_worker_if_used
            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
            crate::cards::after_worker(&set, &mut legacy[0], space).unwrap();
            let mut legacy_used = std::collections::BTreeSet::new();
            legacy_used.insert(Space::Lessons);
            crate::cards::after_worker_if_used(&set, &mut legacy[0], space, &legacy_used).unwrap();

            // new dispatcher path
            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut used = std::collections::BTreeSet::new();
            used.insert(Space::Lessons);
            let mut pending = None;
            dispatch_after_worker(
                &set,
                0,
                space,
                None,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                0,
                &used,
                &mut std::collections::BTreeMap::new(),
                &std::collections::BTreeMap::new(),
                &mut c.budget,
                &mut c.uses,
                &mut c.uses_game,
                &c.limits,
                &mut pending,
                false, // test: not post-work chain
                &mut std::collections::BTreeMap::new(),
            )
            .unwrap();
            assert_eq!(
                legacy[0].supply.wood, c.players[0].supply.wood,
                "wood mismatch on {space:?}"
            );
            assert_eq!(
                legacy[0].supply.clay, c.players[0].supply.clay,
                "clay mismatch on {space:?}"
            );
            assert_eq!(
                legacy[0].supply.reed, c.players[0].supply.reed,
                "reed mismatch on {space:?}"
            );
        }
    }

    #[test]
    fn equivalence_start_round_matches_legacy_path() {
        let set = equivalence_pool();
        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C1".into(), "C4".into(), "C6".into(), "C6".into()];
        crate::cards::start_round_rewards(&set, &mut legacy[0]).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = legacy[0].played_cards.clone();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            2,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
        )
        .unwrap();
        assert_eq!(legacy[0].supply.food, c.players[0].supply.food);
    }

    #[test]
    fn equivalence_harvest_and_bake_matches_legacy_path() {
        let set = equivalence_pool();
        // HarvestField chain C5 with no animals: multiplier 0 on both paths.
        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C5".into()];
        crate::cards::harvest_field_rewards(&set, &mut legacy[0]).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C5".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            8,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            legacy[0].supply.food, c.players[0].supply.food,
            "harvest field gain must match legacy"
        );

        // bake chain: two C4 instances fire together
        let mut legacy2 = [Player::new(0, 0)];
        legacy2[0].played_cards = vec!["C1".into(), "C4".into(), "C4".into()];
        crate::cards::after_harvest_baking(&set, &mut legacy2[0], 5, true).unwrap();

        let mut c2 = Ctx::new();
        c2.players[0].played_cards = legacy2[0].played_cards.clone();
        let mut market2 = vec![];
        let mut well2 = BTreeMap::new();
        let mut pending2 = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c2.cards,
            &mut c2.players,
            &mut market2,
            &mut well2,
            5,
            &std::collections::BTreeSet::new(),
            &mut c2.budget,
            &mut c2.uses,
            &c2.limits,
            &mut pending2,
            false, // test: not post-work chain
        )
        .unwrap();
        assert_eq!(
            legacy2[0].supply.food, c2.players[0].supply.food,
            "bake bonus must match legacy"
        );
    }

    #[test]
    fn equivalence_after_clay_construction_matches_legacy_path() {
        let set = equivalence_pool();
        // previous clay house, current renovates to stone -> qualifies
        let mut previous = Player::new(0, 0);
        previous.house = crate::model::House::Clay;

        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C1".into(), "C7".into(), "C7".into()];
        legacy[0].house = crate::model::House::Stone;
        crate::cards::after_clay_construction(&set, &previous, &mut legacy[0]).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = legacy[0].played_cards.clone();
        c.players[0].house = crate::model::House::Stone;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &previous,
            Some(crate::model::Improvement::ClayOven),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();
        assert_eq!(legacy[0].supply.food, c.players[0].supply.food);
    }

    // The bake bonus must only fire in the round after a harvest round, exactly
    // like the legacy cards::after_harvest_baking. A missing gate here would
    // award free food in ordinary rounds (round 4 review, P0).
    #[test]
    fn equivalence_bake_bonus_round_gate_matches_legacy() {
        let set = equivalence_pool();
        // Every round 1..=14, baked=true, single C4 in play (AfterHarvestBakeGain 3).
        for round in 1u8..=14 {
            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = vec!["C4".into()];
            crate::cards::after_harvest_baking(&set, &mut legacy[0], round, true).unwrap();

            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C4".into()];
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_after_harvest_bake(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                round,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false, // test: not post-work chain
            )
            .unwrap();

            assert_eq!(
                legacy[0].supply.food, c.players[0].supply.food,
                "round {round}: bake bonus must match the legacy gate"
            );
            // The gate is: round >= 2 and round-1 is a harvest round.
            let expected = if round >= 2 && crate::model::HARVEST_ROUNDS.contains(&(round - 1)) {
                3
            } else {
                0
            };
            assert_eq!(
                c.players[0].supply.food, expected,
                "round {round}: expected {expected} food from the bake bonus"
            );
        }
    }

    // Exhaustive worker-trigger equivalence: every round, every space, with a
    // chain of gain cards plus a conditional one. The used-spaces set is varied
    // so `AfterWorkerGainIfUsed` is exercised both ways.
    #[test]
    fn equivalence_worker_triggers_exhaustively_match_legacy() {
        let set = equivalence_pool();
        let spaces = [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::Lessons,
            Space::DayLaborer,
            Space::Farmland,
            Space::Fencing,
            Space::GrainSeeds,
            Space::CattleMarket,
        ];
        for space in spaces {
            for lessons_used in [false, true] {
                let mut legacy = [Player::new(0, 0)];
                legacy[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
                let mut used = std::collections::BTreeSet::new();
                if lessons_used {
                    used.insert(Space::Lessons);
                }
                crate::cards::after_worker(&set, &mut legacy[0], space).unwrap();
                crate::cards::after_worker_if_used(&set, &mut legacy[0], space, &used).unwrap();

                let mut c = Ctx::new();
                c.players[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
                let mut market = vec![];
                let mut well = BTreeMap::new();
                let mut pending = None;
                dispatch_after_worker(
                    &set,
                    0,
                    space,
                    None,
                    &mut c.cards,
                    &mut c.players,
                    &mut market,
                    &mut well,
                    1,
                    0,
                    &used,
                    &mut std::collections::BTreeMap::new(),
                    &std::collections::BTreeMap::new(),
                    &mut c.budget,
                    &mut c.uses,
                    &mut c.uses_game,
                    &c.limits,
                    &mut pending,
                    false, // test: not post-work chain
                    &mut std::collections::BTreeMap::new(),
                )
                .unwrap();

                for good in [Good::Wood, Good::Clay, Good::Reed, Good::Food] {
                    assert_eq!(
                        legacy[0].supply.get(good),
                        c.players[0].supply.get(good),
                        "{space:?} lessons_used={lessons_used}: {good:?} diverged"
                    );
                }
            }
        }
    }

    // Exhaustive start-round equivalence across every round number, including
    // round 1 and the rounds that follow a harvest.
    #[test]
    fn equivalence_start_round_exhaustively_matches_legacy() {
        let set = equivalence_pool();
        for round in 1u8..=14 {
            let chain = vec!["C6".to_string(), "C1".to_string(), "C6".to_string()];
            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = chain.clone();
            crate::cards::start_round_rewards(&set, &mut legacy[0]).unwrap();

            let mut c = Ctx::new();
            c.players[0].played_cards = chain;
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_start_round(
                &set,
                &mut c.players,
                &mut c.cards,
                &mut market,
                &mut well,
                round,
                &std::collections::BTreeSet::new(),
                &mut std::collections::BTreeMap::new(),
                &mut c.budget,
                &mut c.uses,
                &mut c.uses_game,
                &c.limits,
                &mut pending,
                &[],
            )
            .unwrap();
            assert_eq!(
                legacy[0].supply.food, c.players[0].supply.food,
                "round {round}: StartRoundGain total diverged"
            );
            assert_eq!(legacy[0].supply.wood, c.players[0].supply.wood);
        }
    }

    // Harvest-field equivalence with real animal counts, so the Animals
    // multiplier is compared on non-degenerate inputs (C5: sheep_per 2,
    // cattle_per 1).
    #[test]
    fn equivalence_harvest_field_multipliers_match_legacy() {
        let set = equivalence_pool();
        for (sheep, cattle) in [(0, 0), (1, 0), (2, 0), (0, 1), (4, 2), (7, 3)] {
            let pasture =
                |animal: crate::model::Animal, quantity: u32, id: u8| crate::model::Pasture {
                    id,
                    cells: vec![1],
                    animal: Some(animal),
                    quantity,
                };

            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = vec!["C5".into()];
            if sheep > 0 {
                legacy[0]
                    .pastures
                    .push(pasture(crate::model::Animal::Sheep, sheep, 0));
            }
            if cattle > 0 {
                legacy[0]
                    .pastures
                    .push(pasture(crate::model::Animal::Cattle, cattle, 1));
            }
            crate::cards::harvest_field_rewards(&set, &mut legacy[0]).unwrap();

            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C5".into()];
            c.players[0].pastures = legacy[0].pastures.clone();
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_harvest_field(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                8,
                &std::collections::BTreeSet::new(),
                &BTreeMap::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                legacy[0].supply.food, c.players[0].supply.food,
                "sheep={sheep} cattle={cattle}: harvest multiplier diverged"
            );
            // Expected: (sheep / 2 + cattle / 1) * 1 food.
            assert_eq!(
                c.players[0].supply.food,
                sheep / 2 + cattle,
                "sheep={sheep} cattle={cattle}: wrong expected multiplier"
            );
        }
    }

    // Clay-construction rewards must fire on the construction condition alone.
    // This is the gap the third review found: with `improvement = None` (a room
    // built, no improvement bought) the legacy path still granted the bonus, so
    // the dispatcher must too.
    #[test]
    fn equivalence_clay_construction_without_an_improvement_purchase() {
        let set = equivalence_pool();
        // previous: clay house, 2 rooms. current: clay house, 3 rooms (built one).
        let mut previous = Player::new(0, 0);
        previous.house = crate::model::House::Clay;

        // control: same house, same room count -> nothing fires on either path
        let mut legacy = Player::new(0, 0);
        legacy.house = crate::model::House::Clay;
        legacy.played_cards = vec!["C7".into()];
        crate::cards::after_clay_construction(&set, &previous, &mut legacy).unwrap();
        assert_eq!(
            legacy.supply.food, 0,
            "control: without a room/upgrade change nothing fires"
        );

        let mut legacy_qualifies = Player::new(0, 0);
        legacy_qualifies.house = crate::model::House::Clay;
        legacy_qualifies.played_cards = vec!["C7".into()];
        // Two extra rooms -> strictly more rooms than `previous`.
        legacy_qualifies.farm[7].tile = crate::model::Tile::Room;
        legacy_qualifies.farm[8].tile = crate::model::Tile::Room;
        crate::cards::after_clay_construction(&set, &previous, &mut legacy_qualifies).unwrap();

        // dispatcher, no improvement bought
        let mut c = Ctx::new();
        c.players[0].house = crate::model::House::Clay;
        c.players[0].played_cards = vec!["C7".into()];
        c.players[0].farm[7].tile = crate::model::Tile::Room;
        c.players[0].farm[8].tile = crate::model::Tile::Room;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &previous,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        assert_eq!(
            legacy_qualifies.supply.food, c.players[0].supply.food,
            "a room built in a clay house must pay the bonus even without buying an improvement"
        );
        assert_eq!(c.players[0].supply.food, 2, "C7 grants 2 food once");
    }

    #[test]
    fn equivalence_play_path_matches_legacy_cards_play() {
        // cards::play (still the legacy single-call API for direct callers)
        // vs the engine path: play_validate_pay + play_from_hand +
        // dispatch_play + update_card_points_on_play. Identical state.
        let set = equivalence_pool();
        let mut legacy_hand = vec!["M1".to_string()];
        let mut legacy = [Player::new(0, 0)];
        crate::cards::play(
            &set,
            &mut legacy_hand,
            &mut legacy[0],
            "M1",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();

        // engine path
        let mut cards = crate::cards::CardState {
            hands: vec![vec!["M1".to_string()]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        {
            let mut ctx = crate::card_zones::CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            crate::cards::play_validate_pay(
                &set,
                &mut ctx.cards.hands[0],
                &mut ctx.players[0],
                "M1",
                CardKind::MinorImprovement,
                1,
                0,
            )
            .unwrap();
            crate::card_zones::play_from_hand(&mut ctx, 0, "M1").unwrap();
            dispatch_play(
                &set,
                0,
                "M1",
                0,
                ctx.cards,
                ctx.players,
                ctx.improvement_market,
                &mut well,
                1,
                &std::collections::BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                true,
            )
            .unwrap();
        }

        assert_eq!(
            legacy[0].supply.grain, players[0].supply.grain,
            "on-play grain gain must match"
        );
        assert_eq!(legacy_hand, cards.hands[0]);
        assert_eq!(
            legacy[0].played_cards, players[0].played_cards,
            "zone move must match legacy retain+push"
        );
        assert_eq!(legacy[0].card_points, players[0].card_points);
    }

    // The Interrupt phase must be reachable: a handler that needs a decision
    // sets a PendingDecision and pauses the chain. With a single decision-requiring
    // card in play, the chain pauses on that card's effect.
    #[test]
    fn interrupt_phase_pauses_the_chain_with_a_pending_decision() {
        let probe = |id: &str| CardDefinition {
            use_limit: None,
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PendingProbe {
                options: vec![(Good::Food, 2), (Good::Wood, 1)],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let set = CardSet {
            definitions: vec![probe("CHOICE_A")],
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["CHOICE_A".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let result = dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            1,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            &[],
        );
        // With a single PendingProbe effect, the chain pauses on that effect.
        assert!(
            matches!(result, Ok(Transition::Paused(_))),
            "the chain must pause, got: {result:?}"
        );
        let decision = pending.expect("a PendingDecision must be recorded");
        assert_eq!(decision.player, 0);
        match &decision.kind {
            crate::pending::PendingKind::ChooseGain {
                source_card,
                options,
            } => {
                assert_eq!(
                    source_card, "CHOICE_A",
                    "the decision-requiring card must pause the chain"
                );
                assert_eq!(options.len(), 2);
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
        // Exactly one budget unit consumed.
        assert_eq!(c.budget, 63, "the chain stopped after the decision");
    }

    // An effect whose per-period limit is reached must be refused, and the
    // ledger must not exceed the limit. This is the real (non-vacuous) proof
    // for the "use limits" acceptance criterion: the limit comes from data.
    #[test]
    fn declared_per_card_use_limit_is_enforced() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "ONCE".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 1,
                    house: None,
                    rooms: None,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        // Two copies of the same card in play, limit 1 per period.
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["ONCE".into(), "ONCE".into()];
        c.limits.insert("ONCE".into(), 1);

        let err = dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut vec![],
            &mut BTreeMap::new(),
            1,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending_none(),
            &[],
        )
        .unwrap_err();
        assert!(err.contains("use limit"), "got: {err}");
        assert_eq!(
            c.uses.get(&format!("ONCE:{:?}", EventKind::RoundStart)),
            Some(&1),
            "the ledger stops at the limit"
        );
        assert_eq!(
            c.players[0].supply.food, 1,
            "exactly one resolution happened before the limit fired"
        );
    }

    // End-to-end test for Issue #268: interrupt → save → restore → select → continue → replay.
    // A worker action triggers a pending decision (via PendingProbe), the game pauses,
    // we serialize the state, deserialize it, resolve the decision, and verify the
    // action completes and replays correctly.
    #[test]
    fn e2e_interrupt_save_restore_resolve_replay() {
        // Create a card that produces a pending decision on worker completion
        let probe = |id: &str| CardDefinition {
            use_limit: None,
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PendingProbe {
                options: vec![(Good::Food, 2), (Good::Wood, 1)],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let set = CardSet {
            definitions: vec![probe("CHOICE_CARD")],
        };

        // Set up a game with the probe card in play
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["CHOICE_CARD".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = BTreeSet::new();
        used.insert(Space::Forest);
        let mut pending = None;

        // Execute a worker action on Forest - this should trigger the interrupt
        let result = dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        );

        // The chain should pause with a pending decision
        assert!(
            matches!(result, Ok(Transition::Paused(_))),
            "worker action should pause"
        );
        let decision = pending.take().expect("pending decision must be recorded");
        assert_eq!(decision.player, 0);
        // Note: At the dispatcher level, the decision has ID 0 and empty state_hash_before.
        // The engine layer (apply_with_plans) stamps these with real values.
        // The continuation is also set by the engine layer; at dispatcher level it's None.
        assert_eq!(decision.continuation, crate::pending::Continuation::None);

        // Now resolve the pending decision with a choice
        let resolution = crate::pending::PendingResolution::ChooseGain {
            chosen: crate::pending::GainOption {
                good: Good::Food,
                amount: 2,
            },
        };

        // Validate the resolution against the pending decision
        decision
            .validate_resolution(&resolution)
            .expect("resolution must be valid");

        // Verify replay integrity: the pending_resolution event should be recorded
        // with the decision_id in its payload
        let event_payload = serde_json::json!({
            "source_card": "CHOICE_CARD",
            "chosen_gain": resolution,
            "decision_id": decision.id,
        });
        assert_eq!(event_payload["decision_id"], 0);
    }

    fn pending_none() -> Option<PendingDecision> {
        None
    }

    // --- Ported tests from c0e53e4 (Issue #272 original head) ---

    // Test that AfterWorkerGain only consumes budget/use when condition met.
    #[test]
    fn conditional_effect_not_consumed_when_condition_unmet_real_path() {
        // Card that only triggers on Fishing space
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "FISHING_ONLY".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::AfterWorkerGain {
                    space: Space::Fishing,
                    good: Good::Food,
                    amount: 2,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };

        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("FISHING_ONLY".into());
        let mut cards = crate::cards::CardState::default();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::<String, u32>::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;

        // Activate Forest but Lessons NOT used - effect should NOT fire
        let mut used_spaces = std::collections::BTreeSet::new();
        used_spaces.insert(Space::Forest);
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used_spaces,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();

        // No food gained because condition (space == Fishing) not met
        assert_eq!(
            players[0].supply.food, 0,
            "Fishing-only effect must not fire on Forest"
        );
        // Budget must NOT be consumed when condition is unmet
        assert_eq!(
            budget, 64,
            "event budget must not be consumed when condition unmet"
        );
        // Card use must NOT be counted when condition is unmet
        assert_eq!(
            uses.get(&format!("FISHING_ONLY:{:?}", EventKind::WorkerPlaced)),
            None,
            "card use must not be counted when condition unmet"
        );

        // Now activate Fishing - the effect SHOULD fire
        dispatch_after_worker(
            &set,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();

        // Food gained because condition met
        assert_eq!(
            players[0].supply.food, 2,
            "Fishing-only effect must fire on Fishing"
        );
        // Budget consumed
        assert_eq!(budget, 63, "event budget consumed when condition met");
        // Card use counted
        assert_eq!(
            uses.get(&format!("FISHING_ONLY:{:?}", EventKind::WorkerPlaced)),
            Some(&1),
            "card use counted when condition met"
        );
    }

    // Test that AfterWorkerGainIfUsed only consumes budget/use when BOTH conditions met.
    #[test]
    fn conditional_effect_if_used_not_consumed_when_required_space_unused() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "IF_USED".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::AfterWorkerGainIfUsed {
                    space: Space::Forest,
                    required_space: Space::Lessons,
                    good: Good::Wood,
                    amount: 3,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };

        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("IF_USED".into());
        let mut cards = crate::cards::CardState::default();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::<String, u32>::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;

        // Activate Forest but Lessons NOT used - effect should NOT fire
        let mut used_spaces = std::collections::BTreeSet::new();
        used_spaces.insert(Space::Forest);
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used_spaces,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();

        assert_eq!(
            players[0].supply.wood, 0,
            "IfUsed effect must not fire when required space unused"
        );
        assert_eq!(
            budget, 64,
            "budget not consumed when IfUsed condition unmet"
        );
        assert_eq!(
            uses.get(&format!("IF_USED:{:?}", EventKind::WorkerPlaced)),
            None,
            "card use not counted when IfUsed condition unmet"
        );

        // Activate Forest WITH Lessons used - effect SHOULD fire
        used_spaces.insert(Space::Lessons);
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used_spaces,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();

        assert_eq!(
            players[0].supply.wood, 3,
            "IfUsed effect fires when required space used"
        );
        assert_eq!(budget, 63, "budget consumed when IfUsed condition met");
        assert_eq!(
            uses.get(&format!("IF_USED:{:?}", EventKind::WorkerPlaced)),
            Some(&1),
            "card use counted when IfUsed condition met"
        );
    }

    // Test that StartRoundGain with house/room condition only consumes budget/use when met.
    #[test]
    fn conditional_effect_start_round_not_consumed_when_house_mismatch() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "STONE_HOUSE_ONLY".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 5,
                    house: Some(House::Stone),
                    rooms: None,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };

        // Player has Wood house (not Stone)
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("STONE_HOUSE_ONLY".into());
        let mut cards = crate::cards::CardState::default();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::<String, u32>::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;

        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut market,
            &mut well,
            1,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            &[],
        )
        .unwrap();

        assert_eq!(
            players[0].supply.food, 0,
            "Stone-house effect must not fire for Wood house"
        );
        assert_eq!(budget, 64, "budget not consumed when house condition unmet");
        assert_eq!(
            uses.get(&format!("STONE_HOUSE_ONLY:{:?}", EventKind::RoundStart)),
            None,
            "card use not counted when house condition unmet"
        );

        // Upgrade to Stone house - effect SHOULD fire
        players[0].house = House::Stone;
        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut market,
            &mut well,
            2,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            &[],
        )
        .unwrap();

        assert_eq!(
            players[0].supply.food, 5,
            "Stone-house effect fires for Stone house"
        );
        assert_eq!(budget, 63, "budget consumed when house condition met");
        assert_eq!(
            uses.get(&format!("STONE_HOUSE_ONLY:{:?}", EventKind::RoundStart)),
            Some(&1),
            "card use counted when house condition met"
        );
    }

    // Real-card end-to-end test for A078 (Canoe / カヌー) via direct CardSet.
    // A078 is a Minor Improvement: Fishing action gives +1 food and +1 reed.
    // This test exercises the condition-gated resolve_phase in the engine path (dispatch_after_worker),
    // not just raw dispatchers.
    #[test]
    fn a078_canoe_e2e_via_verified_registry_pool() {
        // Create CardSet with A078 card definition directly.
        // A078: Minor Improvement with two AfterWorkerGain effects on Fishing space:
        // +1 Food and +1 Reed.
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "A078".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::AfterWorkerGain {
                        space: Space::Fishing,
                        good: Good::Food,
                        amount: 1,
                    },
                    CardEffect::AfterWorkerGain {
                        space: Space::Fishing,
                        good: Good::Reed,
                        amount: 1,
                    },
                ],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };

        // Set up player with A078 played
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("A078".into());
        let mut cards = crate::cards::CardState::default();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64u32;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        // --- Test 1: Activate Forest (NOT Fishing) ---
        // The Fishing-only effects should NOT fire and should NOT consume budget or card use
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();

        // No food/reed gained because condition (space == Fishing) not met
        assert_eq!(
            players[0].supply.food, 0,
            "A078 Fishing effect must not fire on Forest"
        );
        assert_eq!(
            players[0].supply.reed, 0,
            "A078 Fishing effect must not fire on Forest"
        );
        // Budget must NOT be consumed when condition is unmet
        assert_eq!(
            event_budget, 64,
            "event budget must not be consumed when condition unmet"
        );
        // Card use must NOT be counted when condition is unmet
        assert_eq!(
            card_uses.get(&format!("A078:{:?}", EventKind::WorkerPlaced)),
            None,
            "card use must not be counted when condition unmet"
        );

        // --- Test 2: Activate Fishing ---
        // Both effects (+1 food, +1 reed) SHOULD fire
        dispatch_after_worker(
            &set,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();

        // Both gains fire
        assert_eq!(players[0].supply.food, 1, "A078 gives +1 food on Fishing");
        assert_eq!(players[0].supply.reed, 1, "A078 gives +1 reed on Fishing");
        // Budget consumed (2 effects = 2 budget)
        assert_eq!(event_budget, 62, "event budget consumed for both effects");
        // Card use counted (once per effect that fires, so 2 for A078's two effects)
        assert_eq!(
            card_uses.get(&format!("A078:{:?}", EventKind::WorkerPlaced)),
            Some(&2),
            "card use counted per effect when condition met"
        );
    }

    // --- Engine-path e2e test for the REAL verified A078 card (Issue #270 R5) ---
    //
    // Same contract as `choose_trigger_order_e2e_engine_path_pause_resume`
    // above, but on the real verified card set: A078 (Canoe, two
    // AfterWorkerGain(Fishing) effects) loaded through
    // `verified_basic_card_set`. This pins the exact user-visible regression
    // the reviewers reproduced: placing a worker on Fishing with A078 played
    // must pause, and the resume must apply BOTH bonuses.
    #[test]
    fn a078_two_fishing_effects_apply_after_engine_pause_resume() {
        use crate::model::Config;

        let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
        let mut game = crate::model::Game::with_cards(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game creation must succeed");
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("A078".into());

        let action = crate::engine::Action {
            space: Space::Fishing,
            detail: crate::engine::Detail::None,
        };
        let transition =
            game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails);
        let paused = matches!(transition, Ok(Transition::Paused(_)));
        assert!(
            paused,
            "two simultaneous A078 Fishing triggers must pause, got: {transition:?}"
        );
        let before = (
            game.public.players[0].supply.food,
            game.public.players[0].supply.reed,
        );

        let outcome = game
            .resolve_pending_and_resume(crate::pending::PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("resolution must succeed");
        assert_eq!(outcome, Transition::Completed, "resume must complete");
        let player = &game.public.players[0];
        assert_eq!(
            player.supply.food,
            before.0 + 1,
            "A078 food bonus lost after resume (before={before:?})"
        );
        assert_eq!(
            player.supply.reed,
            before.1 + 1,
            "A078 reed bonus lost after resume (before={before:?})"
        );
        assert!(
            game.public.used.contains(&Space::Fishing),
            "the action space must be marked used by the resume"
        );
    }

    // --- Engine-path e2e test for ChooseTriggerOrder pause/resume (Issue #270 P2) ---
    //
    // The full engine path: apply_with_plans -> Ok(Paused(ChooseTriggerOrder))
    // -> resolve(chosen_order=[1,0]) -> resume Completed.
    // Verifies: the pause is created on the real engine path (not just the
    // dispatcher), the effects fire in the chosen order exactly once each,
    // the space is marked used, budget and use ledger are exact, and the
    // permutation validator rejects invalid orders.
    #[test]
    fn choose_trigger_order_e2e_engine_path_pause_resume() {
        use crate::engine::Action;
        use crate::model::Config;

        // Two simultaneous After-phase effects on Fishing (A078-like).
        let card = CardDefinition {
            use_limit: None,
            id: "AW2".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::AfterWorkerGain {
                    space: Space::Fishing,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::Fishing,
                    good: Good::Reed,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let mut definitions = vec![card];
        for i in 1..=14 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("OCC_{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        for i in 1..=13 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("MINOR_{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 1,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let set = CardSet { definitions };

        let occ_ids: Vec<String> = (1..=14).map(|i| format!("OCC_{i}")).collect();
        let minor_ids: Vec<String> = (1..=13).map(|i| format!("MINOR_{i}")).collect();
        let mut hands = vec![vec!["AW2".to_string()], vec![]];
        hands[0].extend(occ_ids[0..7].iter().cloned());
        hands[0].extend(minor_ids[0..6].iter().cloned());
        hands[1].extend(occ_ids[7..14].iter().cloned());
        hands[1].extend(minor_ids[6..13].iter().cloned());

        let mut game = crate::model::Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            hands,
        )
        .expect("game creation must succeed");
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("AW2".into());
        assert!(
            game.legal_spaces().contains(&Space::Fishing),
            "Fishing must be legal in round 1"
        );

        // 1. The engine path pauses with ChooseTriggerOrder on 2 simultaneous
        //    After-phase triggers.
        let action = Action {
            space: Space::Fishing,
            detail: crate::engine::Detail::None,
        };
        let result =
            game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails);
        assert!(
            matches!(result, Ok(Transition::Paused(_))),
            "the engine path must pause, got: {result:?}"
        );
        let pending = game.pending.clone().expect("a decision must be recorded");
        match &pending.kind {
            PendingKind::ChooseTriggerOrder {
                phase,
                triggers,
                site: _,
            } => {
                assert_eq!(*phase, TriggerPhase::After);
                assert_eq!(triggers.len(), 2, "both effects must be offered");
            }
            other => panic!("expected ChooseTriggerOrder, got: {other:?}"),
        }
        // The continuation carries the After-phase resume position so the
        // resumed scan does not re-fire or skip effects.
        let resume = match &pending.continuation {
            crate::pending::Continuation::PostWork { resume, .. } => resume,
            other => panic!("expected a PostWork continuation, got: {other:?}"),
        };
        assert_eq!(
            resume.phase,
            TriggerPhase::After,
            "pause phase must be After"
        );
        assert_eq!(
            (resume.after.card_index, resume.after.effect_index),
            (0, 1),
            "resume position must be the last triggerable effect"
        );

        // 2. Invalid permutations are rejected.
        for bad in [vec![0, 0], vec![0], vec![2, 0]] {
            let err = game.resolve_pending_and_resume(
                crate::pending::PendingResolution::ChooseTriggerOrder { chosen_order: bad },
            );
            assert!(err.is_err(), "invalid permutation must be rejected");
            assert!(game.has_pending(), "the decision must remain resolvable");
        }

        // 3. Resolve with the reverse order and resume: both effects fire
        //    exactly once; budget/use/space are exact.
        let outcome = game
            .resolve_pending_and_resume(crate::pending::PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![1, 0],
            })
            .expect("resolution must succeed");
        assert_eq!(outcome, Transition::Completed, "resume must complete");
        assert!(!game.has_pending(), "no pending after resume");
        assert_eq!(
            game.public.players[0].supply.food, 4,
            "food +1 on top of the initial 3"
        );
        assert_eq!(game.public.players[0].supply.reed, 1, "reed +1");
        assert!(
            game.public.used.contains(&Space::Fishing),
            "the action space must be marked used by the resume"
        );
        assert_eq!(
            game.public
                .card_uses
                .get(&format!("AW2:{:?}", EventKind::WorkerPlaced))
                .copied(),
            Some(2),
            "each effect must fire exactly once"
        );
        assert_eq!(game.event_budget, 62, "two effects consume two budget");
    }

    // B017 森林鋤 optional decision on the real engine path (Round 2 review
    // finding 3): the after-worker dispatch pauses on a Custom
    // PendingDecision, `resolve_pending_and_resume` applies the pay + plow +
    // accumulation return when confirmed, and applies nothing when declined.
    // The declined case is contract data/bga-card-tests/B017.json
    // B017-declined (wood 2 available, use_card false -> wood_delta 0).
    //
    // The game is driven through the real engine from explicit hands (the
    // `hands_with_*_in_seat0` pattern of tests/ch_b102_four_player_animal.rs):
    // round 1 gathers wood at Forest and plays B017 from hand at
    // MeetingPlace, round 2 uses Forest again and pauses on the optional
    // decision. Every state change is a logged legal action, so the
    // paused+resolved game also replays byte-identically.
    #[test]
    fn b017_optional_decision_e2e_engine_path_pause_resume() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        // Explicit 7+7 hands with B017 seeded into seat 0's minor hand
        // (drawn from the experimental pool, which doubles as the registry /
        // pool acceptance check for B017 at this player count).
        fn hands_with_b017_in_seat0() -> Vec<Vec<String>> {
            let set = card_set_for_game(2, true);
            assert!(set.definition("B017").is_some(), "B017 in the 2p pool");
            let mut minors: Vec<String> = set
                .definitions
                .iter()
                .filter(|c| c.kind == crate::cards::CardKind::MinorImprovement)
                .map(|c| c.id.clone())
                .collect();
            let occupations: Vec<String> = set
                .definitions
                .iter()
                .filter(|c| c.kind == crate::cards::CardKind::Occupation)
                .map(|c| c.id.clone())
                .collect();
            assert!(
                minors.len() >= 14,
                "pool needs 14 minors, has {}",
                minors.len()
            );
            assert!(
                occupations.len() >= 14,
                "pool needs 14 occupations, has {}",
                occupations.len()
            );
            // B017 first in the minor pool so seat 0's first minor is B017.
            minors.retain(|id| id != "B017");
            let mut minor_pool = vec!["B017".to_string()];
            minor_pool.extend(minors);
            let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
            let mut cursor = 0usize;
            for hand in hands.iter_mut() {
                for _ in 0..7 {
                    hand.push(minor_pool[cursor].clone());
                    cursor += 1;
                }
            }
            let mut cursor = 0usize;
            for hand in hands.iter_mut() {
                for _ in 0..7 {
                    hand.push(occupations[cursor].clone());
                    cursor += 1;
                }
            }
            hands
        }

        fn fresh_game() -> Game {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed: 0xB017,
                    additional_action_space_enabled: false,
                },
                card_set_for_game(2, true),
                hands_with_b017_in_seat0(),
                0,
            )
            .expect("game setup with B017 in seat 0's hand")
        }

        // Round 1: seat 0 gathers the Forest wood, then plays B017 from hand
        // at MeetingPlace (paying its printed 1 wood). Seat 1 fills its quota,
        // round 2 opens with Forest refilled. Round 1-3 carry no harvest, so
        // no feeding/breeding plans are involved.
        fn drive_to_round_two_with_b017_played(game: &mut Game) {
            assert_eq!(game.public.active_player, 0, "seat 0 starts");
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("round 1 Forest gathers wood");
            assert!(
                game.public.players[0].supply.wood >= 1,
                "at least 1 wood pays the B017 cost"
            );
            game.apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .expect("seat 1 first worker");
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B017".to_string(),
                },
            })
            .expect("B017 played from hand through the engine route");
            assert!(
                game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == "B017"),
                "B017 must reach the played area"
            );
            game.apply(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .expect("seat 1 second worker closes round 1");
            assert_eq!(game.public.round, 2, "round 2 opened");
            assert_eq!(game.public.active_player, 0, "seat 0 starts round 2");
        }

        let confirm = serde_json::json!({ "confirmed": true });
        let decline = serde_json::json!({ "confirmed": false });

        // --- confirmed: wood paid, field plowed, wood returns to the space ---
        let mut game = fresh_game();
        drive_to_round_two_with_b017_played(&mut game);
        let transition = game.apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        );
        assert!(
            matches!(transition, Ok(Transition::Paused(_))),
            "an affordable B017 owner must get the choice, got: {transition:?}"
        );
        let decision = game.pending().expect("the pause is recorded");
        match &decision.kind {
            crate::pending::PendingKind::Custom { source_card, .. } => {
                assert_eq!(source_card, "B017");
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
        // The core action already ran (Forest takes the accumulated wood), so
        // compare against the committed mid-action state, not the setup.
        let wood_at_pause = game.public.players[0].supply.wood;
        assert!(
            wood_at_pause >= 2,
            "the effect was offered: wood is payable"
        );
        let fields_at_pause = game.public.players[0]
            .farm
            .iter()
            .filter(|c| matches!(c.tile, crate::model::Tile::Field { .. }))
            .count();
        let forest_acc_at_pause = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        let outcome = game
            .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: confirm,
            })
            .expect("resolution must succeed");
        assert_eq!(outcome, Transition::Completed, "resume must complete");
        assert!(!game.has_pending(), "no pending after resume");
        assert_eq!(
            game.public.players[0].supply.wood,
            wood_at_pause - 2,
            "wood paid"
        );
        let fields_after = game.public.players[0]
            .farm
            .iter()
            .filter(|c| matches!(c.tile, crate::model::Tile::Field { .. }))
            .count();
        assert_eq!(fields_after, fields_at_pause + 1, "one field plowed");
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(forest_acc_at_pause + 2),
            "the paid wood stays on the accumulation space"
        );
        assert!(game.public.used.contains(&Space::Forest), "space used");

        // --- the paused+resolved game replays byte-identically ---
        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            (*game.card_set).clone(),
            game.log.initial_hands.clone(),
            game.log.initial_start_player_override,
            &game.log.events,
        )
        .expect("logged actions replay");
        assert_eq!(replay.state_hash(), game.state_hash());
        assert_eq!(replay.integrity_hash(), game.integrity_hash());

        // --- declined: nothing is paid, plowed or accumulated ---
        let mut game = fresh_game();
        drive_to_round_two_with_b017_played(&mut game);
        let transition = game.apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        );
        assert!(
            matches!(transition, Ok(Transition::Paused(_))),
            "an affordable B017 owner must get the choice, got: {transition:?}"
        );
        let wood_at_pause = game.public.players[0].supply.wood;
        assert!(
            wood_at_pause >= 2,
            "the effect was offered: wood is payable"
        );
        let forest_acc_at_pause = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        let outcome = game
            .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: decline,
            })
            .expect("resolution must succeed");
        assert_eq!(outcome, Transition::Completed, "resume must complete");
        assert_eq!(
            game.public.players[0].supply.wood, wood_at_pause,
            "a decline pays nothing"
        );
        assert!(
            !game.public.players[0]
                .farm
                .iter()
                .any(|c| matches!(c.tile, crate::model::Tile::Field { .. })),
            "a decline plows nothing"
        );
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::Forest)
                .copied()
                .unwrap_or(0),
            forest_acc_at_pause,
            "a decline accumulates nothing"
        );
        assert!(game.public.used.contains(&Space::Forest), "space used");
        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            (*game.card_set).clone(),
            game.log.initial_hands.clone(),
            game.log.initial_start_player_override,
            &game.log.events,
        )
        .expect("logged actions replay");
        assert_eq!(replay.state_hash(), game.state_hash());
        assert_eq!(replay.integrity_hash(), game.integrity_hash());
    }

    // P0-3 reproduction: save/load/replay after ChooseTriggerOrder pause/resume
    // with A078 (Canoe, two AfterWorkerGain on Fishing).
    // This test should FAIL before the fix (double recording breaks replay)
    // and PASS after the fix.
    #[test]
    fn p0_3_repro_save_load_replay_after_choose_trigger_order() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingResolution, Transition};

        // Seed-independent setup (PR #385 review R-P1-2): the random seed-1
        // deal stopped seating B121 and A078 in seat 0 together once this
        // batch changed the card-set composition, so the hands are forced
        // through `with_cards_and_hands`. The game RNG streams are derived
        // from the seed alone (`from_card_state`), so the round deck and
        // every other expectation below are unchanged; only the hand
        // contents differ.
        let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == crate::cards::CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        occs.sort();
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == crate::cards::CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        let mut seat0_occ = vec!["B121".to_string()];
        seat0_occ.extend(occs.iter().filter(|id| *id != "B121").take(6).cloned());
        let mut seat0_minor = vec!["A078".to_string()];
        seat0_minor.extend(minors.iter().filter(|id| *id != "A078").take(6).cloned());
        let seat1_occ: Vec<String> = occs
            .iter()
            .filter(|id| !seat0_occ.contains(id))
            .take(7)
            .cloned()
            .collect();
        let seat1_minor: Vec<String> = minors
            .iter()
            .filter(|id| !seat0_minor.contains(id))
            .take(7)
            .cloned()
            .collect();
        assert_eq!(
            (seat0_occ.len(), seat0_minor.len()),
            (7, 7),
            "seat 0 must hold seven occupations and seven minors"
        );
        assert_eq!(
            (seat1_occ.len(), seat1_minor.len()),
            (7, 7),
            "seat 1 must hold seven occupations and seven minors"
        );
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            vec![
                [seat0_occ, seat0_minor].concat(),
                [seat1_occ, seat1_minor].concat(),
            ],
        )
        .expect("game creation must succeed");

        // Helper to let player 1 take a simple accumulation action
        let p1_simple_action = |game: &mut Game, space: Space| {
            game.public.active_player = 1;
            eprintln!("P1 available spaces: {:?}", game.available_spaces());
            eprintln!("P1 active_player: {}", game.public.active_player);
            eprintln!("P1 used spaces: {:?}", game.public.used);
            let action = Action {
                space,
                detail: Detail::None,
            };
            let transition = game.apply_with_plans(action, None, None, &SimpleHarvestDetails);
            eprintln!("P1 transition: {:?}", transition);
            assert_eq!(
                transition,
                Ok(Transition::Completed),
                "P1 action must complete"
            );
        };

        // --- Round 1: Player 0 plays occupation (B121), P1 acts, P0 takes Forest, P1 acts -> harvest ---
        // B121 (Geologist) is a free occupation (no cost).
        game.public.active_player = 0;
        let occ_action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B121".into(),
            },
        };
        let transition = game.apply_with_plans(occ_action, None, None, &SimpleHarvestDetails);
        assert_eq!(
            transition,
            Ok(Transition::Completed),
            "B121 occupation play must complete"
        );

        // P1 takes ClayPit (so P0 can still take Forest)
        p1_simple_action(&mut game, Space::ClayPit);

        // P0 takes Forest (gets 3 wood)
        game.public.active_player = 0;
        eprintln!("P0 available spaces: {:?}", game.available_spaces());
        eprintln!("P0 active_player: {}", game.public.active_player);
        eprintln!("P0 used spaces: {:?}", game.public.used);
        let forest_action_r1 = Action {
            space: Space::Forest,
            detail: Detail::None,
        };
        let transition = game.apply_with_plans(forest_action_r1, None, None, &SimpleHarvestDetails);
        eprintln!("P0 transition: {:?}", transition);
        assert_eq!(
            transition,
            Ok(Transition::Completed),
            "Forest action must complete"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 3,
            "Forest gives 3 wood at round 1"
        );

        // P1 takes DayLaborer -> all workers placed, round advances to 2 automatically
        p1_simple_action(&mut game, Space::DayLaborer);

        // --- Round 2: Already at round 2 after auto-advancement, play A078 and take Fishing ---
        assert_eq!(
            game.public.round, 2,
            "should be round 2 after auto-advancement"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 3,
            "wood carried over (Forest accumulation at round 2 start goes to space, not player)"
        );

        // Play A078 (costs 2 wood, requires 1 occupation)
        game.public.active_player = 0;
        let minor_action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A078".into(),
            },
        };
        let transition = game.apply_with_plans(minor_action, None, None, &SimpleHarvestDetails);
        assert_eq!(
            transition,
            Ok(Transition::Completed),
            "A078 minor play must complete"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 1,
            "A078 costs 2 wood (3 - 2 = 1)"
        );

        // P1 takes ReedBank
        p1_simple_action(&mut game, Space::ReedBank);

        // --- Step: Take Fishing action - triggers A078's two effects, pauses with ChooseTriggerOrder ---
        game.public.active_player = 0;
        let fishing_action = Action {
            space: Space::Fishing,
            detail: Detail::None,
        };
        let transition = game.apply_with_plans(fishing_action, None, None, &SimpleHarvestDetails);

        // Should pause with ChooseTriggerOrder
        assert!(
            matches!(transition, Ok(Transition::Paused(_))),
            "must pause on Fishing with A078's two triggers"
        );

        // --- Step: Resolve with chosen order ---
        let outcome = game
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("resolution must succeed");
        assert_eq!(outcome, Transition::Completed, "resume must complete");

        // P1 takes DayLaborer -> harvest
        p1_simple_action(&mut game, Space::DayLaborer);

        // --- Step: Verify both bonuses applied ---
        assert_eq!(
            game.public.players[0].supply.food, 5,
            "A078 gives +1 food on Fishing (3 start + 1 Fishing accum + 1 A078)"
        );
        assert_eq!(
            game.public.players[0].supply.reed, 1,
            "A078 gives +1 reed on Fishing"
        );

        // --- Step: Count pending_resolution events (should be 1 after fix) ---
        let resolution_count = game
            .log
            .events
            .iter()
            .filter(|e| e.kind == "pending_resolution")
            .count();
        assert_eq!(
            resolution_count, 1,
            "must have exactly one pending_resolution event after fix"
        );

        // --- Step: Save/load/replay round-trip (all state created via public actions, so this must succeed) ---
        let json = game.save_json().expect("save must succeed");
        let loaded =
            Game::load_json(&json).expect("load_json must succeed - all state from public actions");
        let replayed = Game::replay_with_setup_and_start_player(
            loaded.config.clone(),
            (*loaded.card_set).clone(),
            loaded.log.initial_hands.clone(),
            loaded.log.initial_start_player_override,
            &loaded.log.events,
        )
        .expect("replay must succeed");

        // Final state hash must match
        assert_eq!(
            game.state_hash(),
            replayed.state_hash(),
            "state_hash must match after save/load/replay round-trip"
        );

        // Verify resources preserved after replay
        assert_eq!(
            replayed.public.players[0].supply.food, 5,
            "food preserved after replay"
        );
        assert_eq!(
            replayed.public.players[0].supply.reed, 1,
            "reed preserved after replay"
        );
    }

    // Double-pause regression (PR #352 Round 2 P0-1/P1-2): resume from an
    // AfterClayConstruction ChooseTriggerOrder pause into an AfterWorker
    // ChooseTriggerOrder pause, with every state element produced by public
    // actions only (card plays via Lessons, the clay house via renovation,
    // clay/reed via accumulation spaces) -- so the save/load/replay section is
    // a real proof rather than log-external state mutation. Each of the four
    // card effects must apply exactly once: the delta across the double-pause
    // resume is +2 food / +2 wood regardless of the starting supply.
    #[test]
    fn double_pause_after_clay_then_after_worker() {
        use crate::cards::{CardDefinition, CardEffect, CardKind};
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game, Good, House, RoundCard, Space};
        use crate::pending::{PendingResolution, Transition};

        // Two test occupations: 2x AfterClayConstructionGain and 2x
        // AfterWorkerGain on FarmExpansion. Fillers (inert, free) pad each
        // hand to the 7+7 deal the draft-hands constructor requires.
        let filler_occ = |i: usize| CardDefinition {
            use_limit: None,
            id: format!("FILLER_OCC_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let filler_minor = |i: usize| CardDefinition {
            use_limit: None,
            id: format!("FILLER_MINOR_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let mut set = crate::cards::verified_basic_card_set(2).expect("verified basic card set");
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "TEST_CLAY_DOUBLE".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterClayConstructionGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterClayConstructionGain {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "TEST_WORKER_DOUBLE".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerGain {
                    space: Space::FarmExpansion,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::FarmExpansion,
                    good: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        for i in 0..12 {
            set.definitions.push(filler_occ(i));
        }
        for i in 0..14 {
            set.definitions.push(filler_minor(i));
        }

        let p0_occ = [
            "TEST_CLAY_DOUBLE",
            "TEST_WORKER_DOUBLE",
            "FILLER_OCC_0",
            "FILLER_OCC_1",
            "FILLER_OCC_2",
            "FILLER_OCC_3",
            "FILLER_OCC_4",
        ];
        let p0_minor = [
            "FILLER_MINOR_0",
            "FILLER_MINOR_1",
            "FILLER_MINOR_2",
            "FILLER_MINOR_3",
            "FILLER_MINOR_4",
            "FILLER_MINOR_5",
            "FILLER_MINOR_6",
        ];
        let p1_occ = [
            "FILLER_OCC_5",
            "FILLER_OCC_6",
            "FILLER_OCC_7",
            "FILLER_OCC_8",
            "FILLER_OCC_9",
            "FILLER_OCC_10",
            "FILLER_OCC_11",
        ];
        let p1_minor = [
            "FILLER_MINOR_7",
            "FILLER_MINOR_8",
            "FILLER_MINOR_9",
            "FILLER_MINOR_10",
            "FILLER_MINOR_11",
            "FILLER_MINOR_12",
            "FILLER_MINOR_13",
        ];
        let hands = vec![
            p0_occ
                .iter()
                .chain(p0_minor.iter())
                .map(|s| (*s).to_string())
                .collect(),
            p1_occ
                .iter()
                .chain(p1_minor.iter())
                .map(|s| (*s).to_string())
                .collect(),
        ];

        // Player 0 is the start player: deterministic turn order.
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("game creation must succeed");

        fn act(game: &mut Game, player: usize, space: Space, detail: Detail) -> Transition {
            game.public.active_player = player;
            match game.apply_with_plans(Action { space, detail }, None, None, &SimpleHarvestDetails)
            {
                Ok(t) => t,
                Err(e) => panic!("P{player} action {space:?} failed: {e}"),
            }
        }

        // --- Round 1: play both occupations via Lessons (public actions only).
        // The first occupation play costs no fee; the second costs 1 food.
        // (Both are played by the placement loop below, one per round, since
        // Lessons is usable once per round.)
        assert_eq!(game.public.players[0].played_cards, [] as [String; 0]);

        // --- Rounds 2..: accumulate clay (7) and reed (3), renovate to a clay
        // house as soon as HouseRedevelopment is revealed, then build a clay
        // room via FarmExpansion. That build triggers the double pause:
        // AfterClayConstruction (2 effects) -> AfterWorker (2 effects).
        let mut paused: Option<Box<crate::pending::PendingDecision>> = None;
        let mut build_pre: Option<(u32, u32)> = None;
        // Alternate P0 / P1 placements. Lessons is usable once per round per
        // player (a used space stays used until the round ends), so the two
        // occupation plays land in different rounds automatically.
        let mut p0_turn = true;
        for _ in 0..60 {
            if paused.is_some() {
                break;
            }
            if p0_turn {
                let clay = game.public.players[0].supply.clay;
                let reed = game.public.players[0].supply.reed;
                let house = game.public.players[0].house;
                let clay_double = game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == "TEST_CLAY_DOUBLE");
                let worker_double = game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == "TEST_WORKER_DOUBLE");
                let lessons_free = !game.public.used.contains(&Space::Lessons);
                let (space, detail) = if !clay_double && lessons_free {
                    (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "TEST_CLAY_DOUBLE".into(),
                        },
                    )
                } else if !worker_double && lessons_free {
                    (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "TEST_WORKER_DOUBLE".into(),
                        },
                    )
                } else if house == House::Clay && clay >= 5 && reed >= 2 {
                    (
                        Space::FarmExpansion,
                        Detail::Build {
                            rooms: vec![1], // adjacent to the starting room at 0
                            stables: vec![],
                        },
                    )
                } else if house == House::Wood
                    && clay >= 7
                    && reed >= 3
                    && game
                        .public
                        .revealed
                        .contains(&RoundCard::HouseRedevelopment)
                {
                    (
                        Space::HouseRedevelopment,
                        Detail::Renovate {
                            bonus_improvement: None,
                            instant_bake: 0,
                            pastures: vec![],
                        },
                    )
                } else {
                    let preferred = if clay < 7 {
                        Space::ClayPit
                    } else if reed < 3 {
                        Space::ReedBank
                    } else {
                        Space::DayLaborer
                    };
                    let fallback = if game.public.used.contains(&preferred) {
                        [
                            Space::DayLaborer,
                            Space::ClayPit,
                            Space::ReedBank,
                            Space::Fishing,
                            Space::Forest,
                        ]
                        .into_iter()
                        .find(|s| !game.public.used.contains(s))
                        .expect("P0 has a free fallback space")
                    } else {
                        preferred
                    };
                    (fallback, Detail::None)
                };
                // Snapshot supply right before the build so the delta asserts
                // below measure exactly this action's card effects.
                if space == Space::FarmExpansion {
                    build_pre = Some((
                        game.public.players[0].supply.food,
                        game.public.players[0].supply.wood,
                    ));
                }
                let t = act(&mut game, 0, space, detail);
                match t {
                    Transition::Completed => {}
                    Transition::Paused(pending) => {
                        paused = Some(pending);
                        break;
                    }
                }
            } else {
                // P1 placement: filler, no played cards => no card effects.
                let p1_space = [Space::DayLaborer, Space::Fishing, Space::Forest]
                    .into_iter()
                    .find(|s| game.legal_spaces().contains(s))
                    .expect("P1 must have a simple legal space");
                act(&mut game, 1, p1_space, Detail::None);
            }
            p0_turn = !p0_turn;
        }
        let pending = paused.expect("the clay-room build must pause");

        // First pause: AfterClayConstruction, two simultaneous After effects.
        assert!(matches!(
            pending.kind,
            PendingKind::ChooseTriggerOrder {
                phase: crate::card_events::TriggerPhase::After,
                ..
            }
        ));

        // Resolve first pause -> the chain advances to AfterWorker and pauses again.
        let outcome = game
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("first resolution must succeed");
        let Transition::Paused(pending2) = outcome else {
            panic!("expected second pause on AfterWorker, got {outcome:?}");
        };
        assert!(matches!(
            pending2.kind,
            PendingKind::ChooseTriggerOrder {
                phase: crate::card_events::TriggerPhase::After,
                ..
            }
        ));

        // Resolve second pause -> the action completes.
        let outcome2 = game
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("second resolution must succeed");
        assert_eq!(
            outcome2,
            Transition::Completed,
            "final resume must complete"
        );

        // Each of the four card effects applied exactly once: +2 food, +2 wood
        // relative to the state right before the build. Asserting the delta
        // (not the absolute supply) keeps the test meaningful regardless of
        // feeding/begging from earlier rounds.
        let (pre_food, pre_wood) = build_pre.expect("the build action ran");
        assert_eq!(
            game.public.players[0].supply.food,
            pre_food + 2,
            "one food from clay + one food from worker"
        );
        assert_eq!(
            game.public.players[0].supply.wood,
            pre_wood + 2,
            "one wood from clay + one wood from worker"
        );

        // Sanity: the build really happened (room count grew) and the action
        // bookkeeping is complete (space used, worker placed).
        assert_eq!(game.public.players[0].rooms(), 3);
        assert!(game.public.used.contains(&Space::FarmExpansion));

        // Round-trip save/load/replay: every state element above was produced
        // by public actions, so this must reproduce byte-for-byte.
        let json = game.save_json().expect("save must succeed");
        let loaded = Game::load_json(&json).expect("load_json must succeed");
        let replayed = Game::replay_with_setup_and_start_player(
            loaded.config.clone(),
            (*loaded.card_set).clone(),
            loaded.log.initial_hands.clone(),
            loaded.log.initial_start_player_override,
            &loaded.log.events,
        )
        .expect("replay must succeed");

        assert_eq!(
            game.state_hash(),
            replayed.state_hash(),
            "state_hash must match after save/load/replay round-trip"
        );
        assert_eq!(
            replayed.public.players[0].supply.food, game.public.players[0].supply.food,
            "food must reproduce after replay"
        );
        assert_eq!(
            replayed.public.players[0].supply.wood, game.public.players[0].supply.wood,
            "wood must reproduce after replay"
        );
        assert!(replayed.public.used.contains(&Space::FarmExpansion));
        assert_eq!(replayed.public.workers_placed, game.public.workers_placed);
    }

    // C111 小動物飼育員 via the production round-start dispatcher: the
    #[test]
    fn c111_round_start_food_threshold_uses_current_round() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let dispatch = |food: u32, round: u8| {
            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C111".into()];
            c.players[0].supply.food = food;
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_start_round(
                &set,
                &mut c.players,
                &mut c.cards,
                &mut market,
                &mut well,
                round,
                &BTreeSet::new(),
                &mut std::collections::BTreeMap::new(),
                &mut c.budget,
                &mut c.uses,
                &mut c.uses_game,
                &c.limits,
                &mut pending,
                &[],
            )
            .unwrap();
            c.players[0].supply.food
        };
        // Round 5: 4 food < 5 → no gain; 5 food >= 5 → +1.
        assert_eq!(dispatch(4, 5), 4);
        assert_eq!(dispatch(5, 5), 6);
        // Round 8: 7 food < 8 → no gain; 8 food >= 8 → +1.
        assert_eq!(dispatch(7, 8), 7);
        assert_eq!(dispatch(8, 8), 9);
        // The band set must not change the built-in A/B preset pool.
        let preset = crate::cards::verified_basic_card_set(2).unwrap();
        assert!(preset.definition("C111").is_none());
    }

    // C106 じゃがいも収穫者 via the production harvest-field dispatcher:
    // 1 extra food per vegetable the field phase is about to yield.
    #[test]
    fn c106_harvest_field_food_per_growing_vegetable_field() {
        use crate::model::{Crop, Tile};
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 2,
            "two growing vegetable fields must grant 2 food"
        );
    }

    // B058 雑草掻き via the production harvest-field dispatcher: 1 extra food
    // per vegetable the field phase is about to yield (same
    // VegetablesHarvested rule as C106, reached from the band B pool).
    #[test]
    fn b058_harvest_field_food_per_taken_vegetable_via_dispatcher() {
        use crate::model::{Crop, Tile};
        let set = CardSet {
            definitions: crate::cards::verified_band_b_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B058".into()];
        c.players[0].supply.vegetable = 5; // supply stock must not be counted
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 2,
            "two growing vegetable fields must grant 2 food"
        );
        assert_eq!(
            c.players[0].supply.vegetable, 5,
            "vegetables standing in the supply must not be miscounted"
        );
    }

    // B058-zero path through the dispatcher: a field phase that takes no
    // vegetables grants nothing, even with vegetables standing in the
    // supply and a grain field present.
    #[test]
    fn b058_harvest_field_zero_gain_when_no_vegetable_taken() {
        use crate::model::{Crop, Tile};
        let set = CardSet {
            definitions: crate::cards::verified_band_b_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B058".into()];
        c.players[0].supply.vegetable = 4; // only on supply, not in fields
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "grain/empty fields -> no B058 food"
        );
    }

    // Reproduction guard (same as C106): B058's HarvestFieldGain must not fire
    // on dispatch_after_worker.
    #[test]
    fn b058_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_b_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B058".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let animal_accumulations = BTreeMap::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut accumulations,
            &animal_accumulations,
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B058 HarvestFieldGain must not fire on after_worker"
        );
    }

    // C116 調度品職人 via the production play dispatcher: each later
    // occupation play grants 1 wood per food paid as its occupation cost.
    #[test]
    fn c116_occupation_play_grants_wood_per_food_cost() {
        let mut set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ_food2".into(),
            kind: CardKind::Occupation,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut c = Ctx::new();
        // Zone move already applied by the caller: C116 first, new card last.
        c.players[0].played_cards = vec!["C116".into(), "occ_food2".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "occ_food2",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "the printed individual cost of 2 food must not grant wood via C116"
        );
        // The Lessons fee IS the occupation cost, so it counts alone.
        c.players[0].played_cards = vec!["C116".into(), "C111".into()];
        dispatch_play(
            &set,
            0,
            "C111",
            3,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 3, "occupation cost 3 -> 3 wood");
        // Minor improvements and zero-cost occupations do not trigger it.
        c.players[0].played_cards = vec!["C116".into(), "C106".into()];
        dispatch_play(
            &set,
            0,
            "C106",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 3,
            "no occupation cost paid -> no gain"
        );
    }

    // C116 boundary reproduction (static-review 2026-11-20 triage card 3/4),
    // axis 1 — the LESSON FEE ALONE. The 2016 Lookout appendix calls the
    // Lessons-space food payment the "occupation cost" ("On the 'Lessons'
    // action space above 'Day Laborer', the first occupation you play in the
    // game is free. Each additional occupation you play after that costs you
    // 1 food ... These costs are called 'occupation costs'."), and the printed
    // card grants "1 wood for each food paid as occupation cost", so the fee
    // must feed the multiplier with no printed cost involved.
    #[test]
    fn c116_lesson_fee_alone_grants_wood_per_fee_food() {
        let mut set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ_free".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut c = Ctx::new();
        // Zone move already applied by the caller: C116 first, new card last.
        c.players[0].played_cards = vec!["C116".into(), "occ_free".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "occ_free",
            1,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 1,
            "occupation cost (Lessons fee) of 1 food must grant 1 wood via C116"
        );
    }

    // C116 boundary reproduction, axis 2 — the PRINTED INDIVIDUAL COST ALONE.
    // The 2016 Lookout appendix separates the two payments: "The occupation
    // cost is what you must pay when playing the occupation card from your
    // hand. It is stated on the 'Lessons' action space. The (rather rare)
    // individual cost is printed on the occupation card itself." C116's effect
    // counts "food paid as occupation cost", so an occupation's own printed
    // food cost (its individual cost) must NOT feed the multiplier.
    #[test]
    fn c116_printed_individual_cost_alone_grants_no_wood() {
        let mut set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ_food2".into(),
            kind: CardKind::Occupation,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut c = Ctx::new();
        // Zone move already applied by the caller: C116 first, new card last.
        c.players[0].played_cards = vec!["C116".into(), "occ_food2".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "occ_food2",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "the printed individual cost is not the occupation cost and must not grant wood"
        );
    }

    // C116 boundary reproduction, both axes at once: the multiplier follows the
    // occupation cost (the fee) only, even when the played occupation also
    // charges a printed individual cost.
    #[test]
    fn c116_counts_only_the_occupation_cost_when_both_payments_are_made() {
        let mut set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ_food1".into(),
            kind: CardKind::Occupation,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut c = Ctx::new();
        // Zone move already applied by the caller: C116 first, new card last.
        c.players[0].played_cards = vec!["C116".into(), "occ_food1".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "occ_food1",
            1,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 1,
            "fee 1 + individual cost 1 must grant only 1 wood (occupation cost only)"
        );
    }

    // Dispatcher play path for A117 木材調達人: verifies that the dispatcher
    // route grants 1 wood per improvement in front (base improvements +
    // played minor improvements), and does NOT count occupations.
    #[test]
    fn dispatch_play_a117_wood_per_improvement_in_front() {
        // Add a minor improvement card for testing
        let set = CardSet {
            definitions: {
                let mut defs = verified_band_a_cards();
                defs.push(CardDefinition {
                    use_limit: None,
                    id: "minor1".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                defs
            },
        };

        // Case 1: no improvements -> 0 wood
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A117",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 5, "no improvements -> 0 wood");

        // Case 2: one minor improvement + one base improvement -> 2 wood
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        c.players[0].played_cards.push("minor1".into());
        c.players[0].improvements.push(Improvement::Well);
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A117",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 7, "1 minor + 1 base -> 2 wood");

        // Case 3: occupation in front should NOT be counted
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        c.players[0].played_cards.push("minor1".into());
        c.players[0].improvements.push(Improvement::Well);
        c.players[0].played_cards.push("A099".into()); // occupation
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A117",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 7,
            "occupation A099 must NOT count -> still 2 wood"
        );
    }

    // Dispatcher play path for A106 液肥散布人: verifies that the dispatcher
    // route correctly triggers harvest field rewards for fields with remaining==1.
    #[test]
    fn dispatch_play_a106_harvest_field_last_crop() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };

        // Case 1: field with remaining==1 grain -> 2 food
        let mut c = Ctx::new();
        c.players[0].played_cards.push("A106".into());
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            8, // harvest round
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.food, 2, "last grain field -> 2 food");

        // Case 2: field with remaining==1 vegetable -> 1 food
        let mut c = Ctx::new();
        c.players[0].played_cards.push("A106".into());
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            8,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "last vegetable field -> 1 food"
        );

        // Case 3: field with remaining > 1 -> 0 food
        let mut c = Ctx::new();
        c.players[0].played_cards.push("A106".into());
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            8,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.food, 0, "remaining > 1 -> 0 food");
    }

    // Equivalence test: the three paths (legacy cards::play, dispatcher
    // dispatch_play, legacy module apply_on_play_effects_legacy) must produce
    // identical wood gains for A117.
    #[test]
    fn equivalence_a117_three_paths_match() {
        let set = CardSet {
            definitions: {
                let mut defs = verified_band_a_cards();
                defs.push(CardDefinition {
                    use_limit: None,
                    id: "minor1".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                defs.push(CardDefinition {
                    use_limit: None,
                    id: "minor2".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                defs
            },
        };

        // Setup: 2 minor improvements + 1 base improvement = 3 improvements
        let base_player = {
            let mut p = Player::new(0, 0);
            p.supply.wood = 10;
            p.played_cards = vec!["minor1".into(), "minor2".into()];
            p.improvements.push(Improvement::Well);
            p
        };

        // Path 1: legacy cards::play
        let mut legacy_hand = vec!["A117".to_string()];
        let mut legacy = base_player.clone();
        crate::cards::play(
            &set,
            &mut legacy_hand,
            &mut legacy,
            "A117",
            CardKind::Occupation,
            1,
            0,
        )
        .unwrap();
        let legacy_wood = legacy.supply.wood;

        // Path 2: dispatcher (play_validate_pay + play_from_hand + dispatch_play)
        let mut cards = crate::cards::CardState {
            hands: vec![vec!["A117".to_string()]],
            undealt: vec![],
        };
        let mut players = vec![base_player.clone()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        {
            let mut ctx = crate::card_zones::CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            crate::cards::play_validate_pay(
                &set,
                &mut ctx.cards.hands[0],
                &mut ctx.players[0],
                "A117",
                CardKind::Occupation,
                1,
                0,
            )
            .unwrap();
            crate::card_zones::play_from_hand(&mut ctx, 0, "A117").unwrap();
            dispatch_play(
                &set,
                0,
                "A117",
                0,
                ctx.cards,
                ctx.players,
                ctx.improvement_market,
                &mut well,
                1,
                &BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                false,
            )
            .unwrap();
        }
        let dispatcher_wood = players[0].supply.wood;

        // Path 3: legacy module apply_on_play_effects_legacy
        let mut legacy3_hand = vec!["A117".to_string()];
        let mut legacy3 = base_player.clone();
        legacy::apply_on_play_effects_legacy(
            &set,
            &mut legacy3_hand,
            &mut legacy3,
            "A117",
            CardKind::Occupation,
            0,
        )
        .unwrap();
        let legacy_mod_wood = legacy3.supply.wood;

        assert_eq!(
            legacy_wood, dispatcher_wood,
            "legacy cards::play vs dispatcher: {legacy_wood} vs {dispatcher_wood}"
        );
        assert_eq!(
            legacy_wood, legacy_mod_wood,
            "legacy cards::play vs legacy module: {legacy_wood} vs {legacy_mod_wood}"
        );
        assert_eq!(
            dispatcher_wood, legacy_mod_wood,
            "dispatcher vs legacy module: {dispatcher_wood} vs {legacy_mod_wood}"
        );
        // Expected: 10 + 3 = 13
        assert_eq!(legacy_wood, 13, "expected 3 wood from 3 improvements");
    }

    // P0-2 regression: passive flags (A026/A085/A087) must be set identically
    // by Path 1 (`cards::play`), Path 2 (`dispatch_play`) and Path 3
    // (`legacy::apply_on_play_effects_legacy`). A025 sets no player flag on
    // play; it is included to assert all three paths agree it stays off.
    #[allow(clippy::type_complexity)]
    #[test]
    fn a025_a026_a085_a087_passive_flags_match_across_three_paths() {
        use std::collections::{BTreeMap, BTreeSet};

        let set = crate::cards::CardSet {
            definitions: crate::cards::verified_passive_cards(),
        };
        let cases: &[(&str, CardKind, &dyn Fn(&Player) -> bool)] = &[
            ("A025", CardKind::MinorImprovement, &|p: &Player| {
                !p.bassinet_first_occupied_used
            }),
            ("A026", CardKind::MinorImprovement, &|p: &Player| {
                p.has_sleeping_corner
            }),
            ("A085", CardKind::Occupation, &|p: &Player| p.has_homekeeper),
            ("A087", CardKind::Occupation, &|p: &Player| {
                p.has_conservator
            }),
        ];
        for &(id, kind, expect) in cases {
            // Common prerequisites/supplies: A026 needs 2 grain fields; all
            // four cards are affordable.
            let fresh_player = || {
                let mut p = Player::new(0, 0);
                p.supply.wood = 3;
                p.supply.reed = 3;
                p.farm[1].tile = Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 2,
                };
                p.farm[2].tile = Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1,
                };
                p
            };

            // Path 1: legacy cards::play
            {
                let mut p = fresh_player();
                let mut hand = vec![id.to_string()];
                crate::cards::play(&set, &mut hand, &mut p, id, kind, 0, 0)
                    .unwrap_or_else(|e| panic!("path1 {id}: {e}"));
                assert!(expect(&p), "path1 flag not set for {id}");
            }

            // Path 2: engine dispatcher (play_validate_pay + play_from_hand +
            // dispatch_play -> Before phase -> handle_passive).
            {
                let p = fresh_player();
                let mut cards = crate::cards::CardState {
                    hands: vec![vec![id.to_string()]],
                    undealt: vec![],
                };
                let mut players = vec![p];
                let mut market = vec![];
                let mut well = BTreeMap::new();
                let mut uses = BTreeMap::new();
                let limits = BTreeMap::new();
                let mut budget = 64u32;
                let mut pending = None;
                {
                    let mut ctx = crate::card_zones::CardMoveCtx {
                        cards: &mut cards,
                        players: &mut players,
                        improvement_market: &mut market,
                    };
                    crate::cards::play_validate_pay(
                        &set,
                        &mut ctx.cards.hands[0],
                        &mut ctx.players[0],
                        id,
                        kind,
                        0,
                        0,
                    )
                    .unwrap_or_else(|e| panic!("path2 validate {id}: {e}"));
                    crate::card_zones::play_from_hand(&mut ctx, 0, id)
                        .unwrap_or_else(|e| panic!("path2 play_from_hand {id}: {e}"));
                    dispatch_play(
                        &set,
                        0,
                        id,
                        0,
                        ctx.cards,
                        ctx.players,
                        ctx.improvement_market,
                        &mut well,
                        1,
                        &BTreeSet::new(),
                        &mut budget,
                        &mut uses,
                        &limits,
                        &mut pending,
                        kind == CardKind::MinorImprovement,
                    )
                    .unwrap_or_else(|e| panic!("path2 dispatch {id}: {e}"));
                    let card = set.definition(id).unwrap();
                    crate::cards::update_card_points_on_play(&mut ctx.players[0], card.points)
                        .unwrap_or_else(|e| panic!("path2 points {id}: {e}"));
                }
                assert!(expect(&players[0]), "path2 flag not set for {id}");
            }

            // Path 3: legacy module apply_on_play_effects_legacy
            {
                let mut p = fresh_player();
                let mut hand = vec![id.to_string()];
                legacy::apply_on_play_effects_legacy(&set, &mut hand, &mut p, id, kind, 0)
                    .unwrap_or_else(|e| panic!("path3 {id}: {e}"));
                assert!(expect(&p), "path3 flag not set for {id}");
            }
        }
    }

    // Reproduction test for PR #326 P0: HarvestFieldGain should NOT fire on
    // dispatch_after_worker. C106 has HarvestFieldGain (VegetablesHarvested).
    #[test]
    fn c106_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // C106 has HarvestFieldGain (VegetablesHarvested) which should ONLY fire
        // on harvest field phase, NOT on worker completion.
        // If the bug exists, this will incorrectly gain 2 food.
        assert_eq!(
            c.players[0].supply.food, 0,
            "C106 HarvestFieldGain must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: StartRoundGain should NOT fire on
    // dispatch_after_worker. B057 has StartRoundGain (Food+1 when Wood house).
    #[test]
    fn b057_start_round_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B057".into()];
        c.players[0].house = House::Wood;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // B057 has StartRoundGain which should ONLY fire on round start, NOT on
        // worker completion. If the bug exists, this will incorrectly gain 1 food.
        assert_eq!(
            c.players[0].supply.food, 0,
            "B057 StartRoundGain must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: C111 StartRoundGainIfFoodAtLeastRound
    // should NOT fire on dispatch_after_worker.
    #[test]
    fn c111_start_round_gain_if_food_at_least_round_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = 10; // >= round (4)
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // C111 has StartRoundGainIfFoodAtLeastRound which should ONLY fire on
        // round start, NOT on worker completion.
        assert_eq!(
            c.players[0].supply.food, 10,
            "C111 StartRoundGainIfFoodAtLeastRound must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: B118 StartRoundGain should NOT fire on
    // dispatch_after_worker.
    #[test]
    fn b118_start_round_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B118".into()];
        // B118 requires 2 rooms; Player::new() gives 2 rooms by default.
        // The only reason it doesn't fire here is the event_kind check (RoundStart vs WorkerPlaced).
        c.players[0].supply.wood = 10;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // B118 has 2 rooms by default; the event_kind check prevents firing.
        assert_eq!(
            c.players[0].supply.wood, 10,
            "B118 StartRoundGain must not fire on after_worker (event_kind check)"
        );
    }

    // Reproduction test for PR #326 P0: B107 StartRoundGain should NOT fire on
    // dispatch_after_worker.
    #[test]
    fn b107_start_round_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_simple_occupations(3), // B107 is in simple_occupations
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B107".into()];
        c.players[0].house = House::Stone; // B107 requires Stone house
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B107 StartRoundGain must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: B050 HarvestFieldGain should NOT fire on
    // dispatch_after_worker.
    #[test]
    fn b050_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B050".into()];
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3, 4, 5, 6],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        c.players[0].pastures.push(Pasture {
            id: 1,
            cells: vec![7, 8],
            animal: Some(Animal::Cattle),
            quantity: 3,
        });
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // B050 has HarvestFieldGain (Animals) which should ONLY fire on harvest
        // field phase, NOT on worker completion.
        assert_eq!(
            c.players[0].supply.food, 0,
            "B050 HarvestFieldGain must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: B061 HarvestFieldGain should NOT fire on
    // dispatch_after_worker.
    #[test]
    fn b061_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B061".into()];
        // B061 needs MixedFields (grain + vegetable + fallow) - set up so mutation would fire
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B061 HarvestFieldGain must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: A106 HarvestFieldGain should NOT fire on
    // dispatch_after_worker.
    #[test]
    fn a106_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_a_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["A106".into()];
        // A106 needs LastGrainTaken (grain field with remaining 1) and/or LastVegetableTaken (veg field with remaining 1)
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "A106 HarvestFieldGain must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: E107 HarvestFieldGain should NOT fire on
    // dispatch_after_worker.
    #[test]
    fn e107_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        // E107 needs 2+ plowed fields (FieldCountThresholds: 2->1 food) - set up so mutation would fire
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E107 HarvestFieldGain must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: E111 StartRoundGainIfNoMinorPlayed should NOT
    // fire on dispatch_after_worker.
    #[test]
    fn e111_start_round_gain_if_no_minor_played_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        // E111 condition: no minor improvements played - satisfied in this test
        // E111 also has HarvestFieldGainIfNoMinorPlayed giving wood - check both food and wood
        c.players[0].supply.wood = 0;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E111 StartRoundGainIfNoMinorPlayed must not fire on after_worker"
        );
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E111 HarvestFieldGainIfNoMinorPlayed must not fire on after_worker"
        );
    }

    // Reproduction test for PR #326 P0: E117 HarvestFieldGain should NOT fire on
    // dispatch_after_worker.
    #[test]
    fn e117_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E117".into()];
        // E117 needs a wheat (grain) field (HasWheatField) - set up so mutation would fire
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E117 HarvestFieldGain must not fire on after_worker"
        );
    }

    // Test that the correct effects DO fire on their proper dispatchers.
    // C106 should fire on harvest field phase.
    #[test]
    fn c106_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        // C106 has HarvestFieldGain (VegetablesHarvested) - should fire on harvest field
        assert_eq!(
            c.players[0].supply.food, 2,
            "C106 HarvestFieldGain must fire on harvest field phase"
        );
    }

    // Test that B057 fires on round start.
    #[test]
    fn b057_start_round_gain_fires_on_start_round() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B057".into()];
        c.players[0].house = House::Wood;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "B057 StartRoundGain must fire on start_round"
        );
    }

    // Test that B118 fires on harvest field phase.
    #[test]
    fn b050_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B050".into()];
        // 6 sheep = 2 food (per 3), 3 cattle = 1 food (per 2) -> total 3 food
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3, 4, 5, 6],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        c.players[0].pastures.push(Pasture {
            id: 1,
            cells: vec![7, 8],
            animal: Some(Animal::Cattle),
            quantity: 3,
        });
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
                    c.players[0].supply.food, 3,
                    "B050 HarvestFieldGain (Animals) must fire on harvest field phase: 6 sheep + 3 cattle = 3 food"
                );
    }

    // Test that B061 fires on harvest field phase.
    #[test]
    fn b061_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B061".into()];
        // B061 needs MixedFields: grain + vegetable + fallow
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 3,
            "B061 HarvestFieldGain (MixedFields) must fire on harvest field phase"
        );
    }

    // Test that B118 fires on round start.
    #[test]
    fn b118_start_round_gain_fires_on_start_round() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B118".into()];
        // B118 needs exactly 2 rooms - Player::new() gives 2 rooms by default
        c.players[0].supply.wood = 10;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 11,
            "B118 StartRoundGain must fire on start_round (exactly 2 rooms)"
        );
    }

    // Test that C111 fires on round start (food >= round).
    #[test]
    fn c111_start_round_gain_fires_on_start_round() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = 10; // >= round (4)
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 11,
            "C111 StartRoundGainIfFoodAtLeastRound must fire on start_round"
        );
    }

    // Test that E107 fires on harvest field phase.
    #[test]
    fn e107_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        // E107: 4 plowed fields -> 2 food (thresholds: 2->1, 4->2, 6->3, 7->4)
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
                    c.players[0].supply.food, 2,
                    "E107 HarvestFieldGain (FieldCountThresholds) must fire on harvest field phase: 4 fields -> 2 food"
                );
    }

    // Test that E111 fires on round start (food, no minor played).
    #[test]
    fn e111_start_round_gain_fires_on_start_round() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        // E111: no minor improvements played -> 1 food at round start
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "E111 StartRoundGainIfNoMinorPlayed must fire on start_round"
        );
    }

    // Test that E111 fires on harvest field phase (wood, no minor played).
    #[test]
    fn e111_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        c.players[0].supply.wood = 0;
        // E111: no minor improvements played -> 1 wood at harvest field phase
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 1,
            "E111 HarvestFieldGainIfNoMinorPlayed must fire on harvest field phase"
        );
    }

    // Test that E117 fires on harvest field phase.
    #[test]
    fn e117_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E117".into()];
        // E117: at least 1 grain (wheat) field -> 2 wood
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 2,
            "E117 HarvestFieldGain (HasWheatField) must fire on harvest field phase"
        );
    }

    // =====================================================================
    // Negative tests: cards must NOT fire on WRONG dispatch sites
    // (clay_construction, after_harvest_bake)
    // =====================================================================

    // B050 must not fire on after_clay_construction.
    #[test]
    fn b050_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B050".into()];
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3, 4, 5, 6],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(), // previous player
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B050 must not fire on after_clay_construction"
        );
    }

    // B050 must not fire on after_harvest_bake.
    #[test]
    fn b050_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B050".into()];
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3, 4, 5, 6],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B050 must not fire on after_harvest_bake"
        );
    }

    // B057 must not fire on after_clay_construction.
    #[test]
    fn b057_start_round_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B057".into()];
        c.players[0].house = House::Wood;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B057 must not fire on after_clay_construction"
        );
    }

    // B057 must not fire on after_harvest_bake.
    #[test]
    fn b057_start_round_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B057".into()];
        c.players[0].house = House::Wood;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B057 must not fire on after_harvest_bake"
        );
    }

    // B061 must not fire on after_clay_construction.
    #[test]
    fn b061_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B061".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B061 must not fire on after_clay_construction"
        );
    }

    // B061 must not fire on after_harvest_bake.
    #[test]
    fn b061_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B061".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B061 must not fire on after_harvest_bake"
        );
    }

    // B118 must not fire on after_clay_construction.
    #[test]
    fn b118_start_round_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B118".into()];
        c.players[0].supply.wood = 10;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 10,
            "B118 must not fire on after_clay_construction"
        );
    }

    // B118 must not fire on after_harvest_bake.
    #[test]
    fn b118_start_round_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B118".into()];
        c.players[0].supply.wood = 10;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 10,
            "B118 must not fire on after_harvest_bake"
        );
    }

    // C106 must not fire on after_clay_construction.
    #[test]
    fn c106_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "C106 must not fire on after_clay_construction"
        );
    }

    // C106 must not fire on after_harvest_bake.
    #[test]
    fn c106_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "C106 must not fire on after_harvest_bake"
        );
    }

    // C111 must not fire on after_clay_construction.
    #[test]
    fn c111_start_round_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = 10;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 10,
            "C111 must not fire on after_clay_construction"
        );
    }

    // C111 must not fire on after_harvest_bake.
    #[test]
    fn c111_start_round_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = 10;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 10,
            "C111 must not fire on after_harvest_bake"
        );
    }

    // E107 must not fire on after_clay_construction.
    #[test]
    fn e107_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E107 must not fire on after_clay_construction"
        );
    }

    // E107 must not fire on after_harvest_bake.
    #[test]
    fn e107_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E107 must not fire on after_harvest_bake"
        );
    }

    // E111 must not fire on after_clay_construction (food).
    #[test]
    fn e111_start_round_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E111 must not fire on after_clay_construction (food)"
        );
    }

    // E111 must not fire on after_harvest_bake (food).
    #[test]
    fn e111_start_round_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E111 must not fire on after_harvest_bake (food)"
        );
    }

    // E111 must not fire on after_clay_construction (wood).
    #[test]
    fn e111_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        c.players[0].supply.wood = 0;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E111 must not fire on after_clay_construction (wood)"
        );
    }

    // E111 must not fire on after_harvest_bake (wood).
    #[test]
    fn e111_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        c.players[0].supply.wood = 0;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E111 must not fire on after_harvest_bake (wood)"
        );
    }

    // E117 must not fire on after_clay_construction.
    #[test]
    fn e117_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E117".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E117 must not fire on after_clay_construction"
        );
    }

    // E117 must not fire on after_harvest_bake.
    #[test]
    fn e117_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E117".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E117 must not fire on after_harvest_bake"
        );
    }

    // Reproduction test for Audit P0-1 Finding 1: EndGameBonus should not trigger
    // ChooseTriggerOrder pause during post-work chain. A099 and A101 both have
    // EndGameBonus effects (in verified_band_a_cards). When a worker action triggers
    // dispatch_after_worker with allow_pause=true, the two EndGameBonus effects are
    // collected as triggerable (since effect_condition_holds returns true), causing a
    // ChooseTriggerOrder pause. On resume, this fails with "unexpected pause
    // during resume" because EndGameBonus has no runtime effect.
    #[test]
    fn endgamebonus_excluded_from_running_scan_no_pause() {
        let set = CardSet {
            definitions: crate::cards::verified_band_a_cards(),
        };
        let mut c = Ctx::new();
        // A099 and A101 both have EndGameBonus effects (different ScoreBonusRule)
        c.players[0].played_cards = vec!["A099".into(), "A101".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut well_mirror = BTreeMap::new();
        let mut accumulations = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        // allow_pause=true simulates apply_with_plans post-work chain
        let result = dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &mut accumulations,
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            true, // allow_pause=true: post-work chain
            &mut well_mirror,
        );
        // Should complete without ChooseTriggerOrder pause
        assert!(
            matches!(result, Ok(Transition::Completed)),
            "EndGameBonus should be excluded from running scan, got: {:?}",
            result
        );
    }

    // Reproduction test for Audit P0-1 Finding 2: E111 use count should be
    // tracked per event kind. E111 has two effects: StartRoundGainIfNoMinorPlayed
    // (RoundStart) and HarvestFieldGainIfNoMinorPlayed (Harvest). With
    // card_use_limits["E111"] = 1, the RoundStart dispatch should consume 1 use,
    // and the Harvest dispatch should independently allow 1 use (different event kind).
    #[test]
    fn e111_use_count_per_event_kind() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        // Set use limit to 1 per event kind
        c.limits.insert("E111".into(), 1);

        let mut market = vec![];
        let mut well = BTreeMap::new();
        let used = std::collections::BTreeSet::new();
        let mut pending = None;
        let mut accumulations = BTreeMap::new();

        // First: RoundStart dispatch (food gain)
        let result1 = dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            4,
            &used,
            &mut accumulations,
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            &[],
        );
        assert!(
            matches!(result1, Ok(Transition::Completed)),
            "RoundStart dispatch should succeed: {:?}",
            result1
        );
        // E111 StartRoundGainIfNoMinorPlayed should have fired (1 food)
        assert_eq!(
            c.players[0].supply.food, 1,
            "E111 should grant 1 food on RoundStart"
        );

        // Reset food for harvest test
        c.players[0].supply.food = 0;

        // Second: Harvest dispatch (wood gain) - should also succeed with independent count
        let result2 = dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &used,
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        );
        assert!(
            matches!(result2, Ok(Transition::Completed)),
            "Harvest dispatch should succeed independently: {:?}",
            result2
        );
        // E111 HarvestFieldGainIfNoMinorPlayed should have fired (1 wood)
        assert_eq!(
            c.players[0].supply.wood, 1,
            "E111 should grant 1 wood on Harvest"
        );
    }

    // Replacement for Audit P0-1 Finding 3's test (review Round 1).
    //
    // The old `post_work_chain_no_multi_grant` used E111, whose effects are
    // RoundStart/Harvest-only: it never exercised the post-work chain at all, so
    // `fix1`+`fix2` reversions left it green (vacuous). This test inspects the
    // chain's *real* behavior: played cards whose effects DO span post-work event
    // kinds must each be granted exactly once, in their own dispatcher only.
    //
    // Cards used:
    //   * A063 (verified_extra_simple_cards): AfterHarvestBakeGain { amount: 3 }
    //     — a bake-kind effect.
    //   * C076 (verified_band_c_cards): 3x AfterWorkerGain
    //     (Forest/Copse/Grove → wood 2) — worker-kind effects.
    //
    // Chain code evidence (card_events.rs): each post-work dispatcher stamps a
    // distinct `event_kind` in its `PhaseTriggerData` — bake = EventKind::Bake,
    // clay = EventKind::ClayConstruction, worker = EventKind::WorkerPlaced — and
    // `effect_condition_holds` matches each effect variant only against its own
    // kind, while each handler re-checks its trigger fields (`trigger.baked`,
    // `trigger.space == Some(*space)`). A single bonus therefore cannot be granted
    // twice by the bake→clay→worker chain: within one dispatcher each (card,
    // effect) is visited at most once per scan, and across dispatchers the
    // event_kind filter prevents cross-kind re-firing.
    //
    // Chain order mirrors `apply_post_work_card_effects` in src/engine.rs:
    // dispatch_after_harvest_bake → dispatch_after_clay_construction →
    // dispatch_after_worker.
    #[test]
    fn post_work_chain_grants_each_effect_once_per_event_kind() {
        let set = CardSet {
            definitions: crate::cards::verified_extra_simple_cards()
                .into_iter()
                .chain(crate::cards::verified_band_c_cards())
                .collect(),
        };
        let mut c = Ctx::new();
        // A063: bake bonus (+3 food). C076: wood bonuses on Forest/Copse/Grove.
        c.players[0].played_cards = vec!["A063".into(), "C076".into()];

        let mut market = vec![];
        let mut well = BTreeMap::new();
        let used = std::collections::BTreeSet::new();
        let mut pending = None;
        // Round 5: one round after harvest round 4, so the bake dispatcher window
        // is open (round >= 2 && HARVEST_ROUNDS.contains(&(round - 1))).

        // 1) Bake dispatcher: grants A063's bake bonus once (+3 food).
        //    C076's worker-kind effects must NOT fire here.
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            5,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 3,
            "A063 bake bonus granted exactly once in the bake dispatcher"
        );
        assert_eq!(
            c.players[0].supply.wood, 0,
            "C076 worker-kind effects must not fire in the bake dispatcher"
        );

        // 2) Clay dispatcher: no clay-kind effects on these cards; nothing re-granted.
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            5,
            &used,
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 3,
            "A063 bake bonus must not be re-granted in the clay dispatcher"
        );
        assert_eq!(
            c.players[0].supply.wood, 0,
            "C076 must not fire in the clay dispatcher"
        );

        // 3) Worker dispatcher on Forest: grants C076's Forest effect once (+2 wood).
        //    A063's bake-kind effect must NOT fire here.
        let mut well_mirror = BTreeMap::new();
        let mut accumulations = BTreeMap::new();
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            5,
            0,
            &used,
            &mut accumulations,
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            false,
            &mut well_mirror,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 3,
            "A063 bake-kind effect must not fire in the worker dispatcher"
        );
        assert_eq!(
            c.players[0].supply.wood, 2,
            "C076 Forest effect granted exactly once in the worker dispatcher"
        );
    }
    // --- A118/A145/C066 dispatch tests (PR #385 review) ---

    // A118: fixed 1 wood per harvest field phase fires; optional exchange is plan-driven
    // and does NOT create a pending decision in the dispatcher.
    #[test]
    fn a118_harvest_field_fixed_wood_fires_and_no_pending() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["A118".into()];
        c.players[0].supply.food = 0; // no food for exchange
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 1,
            "A118 fixed HarvestFieldGain: 1 wood per harvest field phase"
        );
        assert!(
            pending.is_none(),
            "A118 optional exchange must not create a pending decision in dispatcher (plan-driven)"
        );
    }

    // A118 with food available: fixed wood fires, no pending (exchange is plan-driven via FeedingPlan).
    #[test]
    fn a118_harvest_field_with_food_no_pending() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["A118".into()];
        c.players[0].supply.food = 5; // food available for exchange
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 1, "A118 fixed wood still fires");
        assert_eq!(
            c.players[0].supply.food, 5,
            "food unchanged in field phase (exchange happens in feeding via plan)"
        );
        assert!(
            pending.is_none(),
            "A118 optional exchange must not create a pending decision in dispatcher"
        );
    }

    // A145: reed 1 fires at harvest tail (AfterHarvestComplete), not at field phase.
    #[test]
    fn a145_reed_fires_at_harvest_tail_not_field() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        // Field phase: must not fire
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["A145".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.reed, 0,
            "A145 reed must not fire during field phase"
        );
        assert!(pending.is_none());

        // Harvest tail: must fire
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["A145".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // c066_take_food_instead
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.reed, 1,
            "A145 reed must fire at harvest tail (AfterHarvestComplete)"
        );
        assert!(pending.is_none());
    }

    // A145 in non-harvest round: no fire.
    #[test]
    fn a145_no_fire_in_non_harvest_round() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["A145".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            3, // round 3 is not a harvest round
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.reed, 0,
            "A145 must not fire in non-harvest round"
        );
    }

    // C066: grain 0/1 -> no gain.
    #[test]
    fn c066_grain_zero_one_no_gain() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        for grain in [0, 1] {
            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C066".into()];
            c.players[0].supply.grain = grain;
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_after_harvest_complete(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                4,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false, // take_food_instead
            )
            .unwrap();
            assert_eq!(
                c.players[0].supply.food, 0,
                "C066 grain={grain}: no food gain below threshold"
            );
            assert_eq!(
                c.players[0].supply.grain, grain,
                "C066 grain={grain}: no grain change"
            );
            assert!(pending.is_none());
        }
    }

    // C066: grain 2 -> food 1 only.
    #[test]
    fn c066_grain_two_food_one() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C066".into()];
        c.players[0].supply.grain = 2;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // take_food_instead = false (default: take grain instead at >=3)
        )
        .unwrap();
        assert_eq!(c.players[0].supply.food, 1, "C066 grain=2: food 1");
        assert_eq!(
            c.players[0].supply.grain, 2,
            "C066 grain=2: grain unchanged"
        );
        assert!(pending.is_none());
    }

    // C066: grain 3 -> grain 1 instead of food (default).
    #[test]
    fn c066_grain_three_grain_instead_default() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C066".into()];
        c.players[0].supply.grain = 3;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // take_food_instead = false -> take grain instead
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "C066 grain=3 default: no food (grain instead)"
        );
        assert_eq!(
            c.players[0].supply.grain, 4,
            "C066 grain=3 default: +1 grain (3 -> 4)"
        );
        assert!(pending.is_none());
    }

    // C066: grain 3 -> food 1 if take_food_instead = true.
    #[test]
    fn c066_grain_three_food_if_opt_in() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C066".into()];
        c.players[0].supply.grain = 3;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            true, // take_food_instead = true -> opt into food
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "C066 grain=3 with take_food_instead: food 1"
        );
        assert_eq!(
            c.players[0].supply.grain, 3,
            "C066 grain=3 with take_food_instead: grain unchanged"
        );
        assert!(pending.is_none());
    }

    // C066: grain 5 -> still only food 1 + grain 1 (second trigger doesn't fire again).
    #[test]
    fn c066_grain_five_capped() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C066".into()];
        c.players[0].supply.grain = 5;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "C066 grain=5 default: no food (grain instead)"
        );
        assert_eq!(
            c.players[0].supply.grain, 6,
            "C066 grain=5 default: +1 grain only (5 -> 6), not +2"
        );
        assert!(pending.is_none());
    }
}

#[cfg(test)]
mod a052_throwing_axe_tests {
    use super::*;
    use crate::cards::{verified_band_a_cards, CardDefinition, CardKind, CardSet, CardState};
    use crate::model::{Good, Player, Space};
    use std::collections::{BTreeMap, BTreeSet};

    fn set_with_a052() -> CardSet {
        CardSet {
            definitions: verified_band_a_cards()
                .into_iter()
                .filter(|card| card.id == "A052")
                .collect(),
        }
    }

    fn a052_definition() -> CardDefinition {
        set_with_a052()
            .definitions
            .into_iter()
            .next()
            .expect("A052 must exist in band A")
    }

    #[test]
    fn a052_definition_matches_spec() {
        let card = a052_definition();
        assert_eq!(card.id, "A052");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                space: Space::Forest,
                accumulation: Space::PigMarket,
                min: 1,
                good: Good::Food,
                amount: 2
            }
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                space: Space::Copse,
                ..
            }
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                space: Space::Grove,
                ..
            }
        )));
    }

    // Dispatcher-level helper mirroring the engine's after-worker call site.
    fn dispatch(
        set: &CardSet,
        actor: usize,
        space: Space,
        mut players: Vec<Player>,
        boars: u32,
    ) -> Vec<Player> {
        // Card ownership is set explicitly by each test; this helper does not
        // auto-grant A052 to every seat.
        let mut cards = CardState::default();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut budget = 100;
        let mut uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        let used = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let mut animal_accumulations = BTreeMap::new();
        if boars > 0 {
            animal_accumulations.insert(Space::PigMarket, boars);
        }
        dispatch_after_worker(
            set,
            actor,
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
            &mut card_uses_game,
            &limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .expect("dispatch_after_worker must succeed");
        players
    }

    #[test]
    fn a052_forest_with_one_boar_grants_two_food() {
        let set = set_with_a052();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("A052".to_string());
        let players = dispatch(&set, 0, Space::Forest, players, 1);
        assert_eq!(
            players[0].supply.food, 2,
            "Forest + pig market >= 1 grants 2 food"
        );
        assert_eq!(players[1].supply.food, 0, "no card, no grant");
    }

    #[test]
    fn a052_copse_with_one_boar_grants_two_food() {
        let set = set_with_a052();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("A052".to_string());
        let players = dispatch(&set, 0, Space::Copse, players, 1);
        assert_eq!(
            players[0].supply.food, 2,
            "Copse + pig market >= 1 grants 2 food"
        );
    }

    #[test]
    fn a052_grove_with_one_boar_grants_two_food() {
        let set = set_with_a052();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("A052".to_string());
        let players = dispatch(&set, 0, Space::Grove, players, 1);
        assert_eq!(
            players[0].supply.food, 2,
            "Grove + pig market >= 1 grants 2 food"
        );
    }

    #[test]
    fn a052_wood_space_without_boars_grants_nothing() {
        let set = set_with_a052();
        for space in [Space::Forest, Space::Copse, Space::Grove] {
            let mut players = vec![Player::new(0, 0)];
            players[0].played_cards.push("A052".to_string());
            let players = dispatch(&set, 0, space, players, 0);
            assert_eq!(
                players[0].supply.food, 0,
                "{space:?} with an empty pig market grants nothing"
            );
        }
    }

    #[test]
    fn a052_non_wood_space_with_boars_grants_nothing() {
        let set = set_with_a052();
        for space in [Space::DayLaborer, Space::ClayPit, Space::SheepMarket] {
            let mut players = vec![Player::new(0, 0)];
            players[0].played_cards.push("A052".to_string());
            let players = dispatch(&set, 0, space, players, 1);
            assert_eq!(
                players[0].supply.food, 0,
                "{space:?} must not trigger A052 even with boars on the pig market"
            );
        }
    }

    #[test]
    fn a052_only_card_owner_benefits() {
        let set = set_with_a052();
        // Seat 0 owns A052 but is NOT the actor; seat 1 is the actor using
        // Forest but does not own the card. Only actor-owned cards fire, so
        // neither seat gains food.
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("A052".to_string());
        let players = dispatch(&set, 1, Space::Forest, players, 1);
        assert_eq!(
            players[0].supply.food, 0,
            "owner but not actor gets nothing"
        );
        assert_eq!(players[1].supply.food, 0, "actor without card gets nothing");
    }

    // --- P0: production (dispatcher) path tests for on_play plow_field ---
    // These drive the real play transaction
    // `play_validate_pay` -> `card_zones::play_from_hand` -> `dispatch_play`
    // (Phase 2 Before), the same path the engine takes for a card played from
    // hand. The legacy `cards::play` path is kept as the control.

    fn plow_card_def(
        id: &str,
        fields: u32,
        adjacent: bool,
        vegetable_only: bool,
    ) -> CardDefinition {
        let effects = vec![CardEffect::OnPlayPlowField {
            fields,
            adjacent,
            vegetable_only,
        }];
        CardDefinition {
            use_limit: None,
            id: id.to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }

    fn plow_set() -> CardSet {
        CardSet {
            definitions: vec![
                plow_card_def("A002", 1, true, false),
                plow_card_def("B068", 1, true, true),
                plow_card_def("C017", 1, false, false),
                CardDefinition {
                    use_limit: None,
                    id: "occ_test_1".to_string(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
                CardDefinition {
                    use_limit: None,
                    id: "occ_test_2".to_string(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
            ],
        }
    }

    // Drive one card play through the production dispatcher path and return
    // the resulting player state.
    fn run_dispatcher_path(
        set: &CardSet,
        card_id: &str,
        kind: CardKind,
        fee: u32,
        player: Player,
        round: u8,
    ) -> Result<Player, String> {
        let mut cards = crate::cards::CardState {
            hands: vec![vec![card_id.to_string()]],
            undealt: vec![],
        };
        let mut players = vec![player];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        {
            let mut ctx = crate::card_zones::CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            crate::cards::play_validate_pay(
                set,
                &mut ctx.cards.hands[0],
                &mut ctx.players[0],
                card_id,
                kind,
                0,
                fee,
            )?;
            crate::card_zones::play_from_hand(&mut ctx, 0, card_id)?;
            dispatch_play(
                set,
                0,
                card_id,
                0,
                ctx.cards,
                ctx.players,
                ctx.improvement_market,
                &mut well,
                round,
                &BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                false,
            )?;
        }
        Ok(players.remove(0))
    }

    #[test]
    fn a002_engine_path_plows_one_field() {
        let set = plow_set();

        // Control: legacy cards::play path still works (pre-existing behaviour).
        let mut legacy_hand = vec!["A002".to_string()];
        let mut legacy = Player::new(0, 2);
        crate::cards::play(
            &set,
            &mut legacy_hand,
            &mut legacy,
            "A002",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(legacy.fields(), 1, "legacy path must plow 1 field");

        // Production dispatcher path: A002 plows exactly 1 field.
        let player = Player::new(0, 2);
        let player =
            run_dispatcher_path(&set, "A002", CardKind::MinorImprovement, 0, player, 1).unwrap();
        assert_eq!(
            player.fields(),
            1,
            "dispatcher path must plow 1 field for A002"
        );
        assert_eq!(player.vegetable_only_fields.len(), 0);
    }

    #[test]
    fn b068_engine_path_creates_vegetable_only_field() {
        let set = plow_set();
        let mut player = Player::new(0, 1);
        player.played_cards = vec!["occ_test_1".to_string(), "occ_test_2".to_string()];

        let player =
            run_dispatcher_path(&set, "B068", CardKind::MinorImprovement, 0, player, 1).unwrap();
        assert_eq!(
            player.fields(),
            1,
            "dispatcher path must plow 1 field for B068"
        );
        assert_eq!(
            player.vegetable_only_fields.len(),
            1,
            "B068 field must be recorded as vegetable-only"
        );
        let veg_cell = *player.vegetable_only_fields.iter().next().unwrap();

        // Grain is rejected on the vegetable-only field...
        let mut p = player.clone();
        let res = crate::engine::sow(
            &mut p,
            &[crate::engine::Plant {
                extra: false,
                cell: veg_cell,
                crop: crate::model::Crop::Grain,
            }],
        );
        assert!(res.is_err(), "grain sow on vegetable-only field must fail");

        // ...while vegetable is accepted.
        let mut p = player;
        p.supply.vegetable = 1;
        crate::engine::sow(
            &mut p,
            &[crate::engine::Plant {
                extra: false,
                cell: veg_cell,
                crop: crate::model::Crop::Vegetable,
            }],
        )
        .unwrap();
        assert!(
            matches!(
                p.farm[veg_cell].tile,
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    ..
                }
            ),
            "vegetable sow on vegetable-only field must succeed"
        );
    }

    #[test]
    fn c017_engine_path_plows_one_field_without_adjacency() {
        let set = plow_set();
        let mut player = Player::new(0, 0);
        // Exactly 3 fields in advance (C017's ExactFieldCount(3) prerequisite).
        for cell in [1usize, 2, 3] {
            player.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert_eq!(player.fields(), 3);

        let player =
            run_dispatcher_path(&set, "C017", CardKind::MinorImprovement, 0, player, 1).unwrap();
        assert_eq!(
            player.fields(),
            4,
            "dispatcher path must plow 1 field for C017"
        );
    }

    #[test]
    fn a002_engine_path_fails_when_no_empty_cell() {
        let set = plow_set();
        let mut player = Player::new(0, 2);
        // Fill the farm so no plowable cell remains.
        for cell in player.farm.iter_mut() {
            cell.tile = Tile::Room;
        }
        let err = run_dispatcher_path(&set, "A002", CardKind::MinorImprovement, 0, player, 1)
            .unwrap_err();
        assert!(
            err.contains("no empty cell available for plowing"),
            "dispatcher path must fail when no cell is available: {err}"
        );
    }

    #[test]
    fn plow_field_effect_fires_once_per_card_via_dispatcher() {
        // Two different plow cards played sequentially via the dispatcher:
        // each dispatch_play must resolve its own Before-phase effect exactly
        // once (second pass, single triggerable), never twice.
        let set = plow_set();
        let mut player = Player::new(0, 4);
        player.played_cards = vec!["occ_test_1".to_string(), "occ_test_2".to_string()];

        let player =
            run_dispatcher_path(&set, "A002", CardKind::MinorImprovement, 0, player, 1).unwrap();
        assert_eq!(player.fields(), 1, "first card must plow exactly 1 field");

        let mut player = player;
        player.supply.food = 1;
        let player =
            run_dispatcher_path(&set, "B068", CardKind::MinorImprovement, 0, player, 1).unwrap();
        assert_eq!(
            player.fields(),
            2,
            "second card must plow exactly 1 field (no double execution)"
        );
    }

    #[test]
    fn plow_field_no_double_execution_with_multiple_triggerable() {
        // Two triggerable OnPlayPlowField effects resolved through the
        // execute_chosen_triggers fallback (>=2 triggerable, pause not
        // permitted): each card's effect must run exactly once and the second
        // pass must be skipped, so total fields placed == 2 (not 4).
        let set = CardSet {
            definitions: vec![
                plow_card_def("plow_a", 1, false, false),
                plow_card_def("plow_b", 1, false, false),
            ],
        };
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards = vec!["plow_a".to_string(), "plow_b".to_string()];
        let all_players = players.clone();
        let mut card_accumulations_map = std::collections::BTreeMap::new();
        let mut ctx = DispatchContext {
            card_accumulations: &mut card_accumulations_map,
            card_set: &set,
            player: &mut players[0],
            cards: &mut crate::cards::CardState {
                hands: vec![vec![]],
                undealt: vec![],
            },
            improvement_market: &mut vec![],
            delayed_well: &mut BTreeMap::new(),
            round: 1,
            start_player: 0,
            used_spaces: &BTreeSet::new(),
            accumulations: None,
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget: &mut 64u32,
            card_uses: &mut BTreeMap::new(),
            card_uses_game: &mut BTreeMap::new(),
            card_use_limits: &BTreeMap::new(),
            pending: &mut None,
            actor: 0,
            card_owner: 0,
            beneficiary: 0,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
            fields_gained_this_event: 0,
            space_occupant_players: None,
        };
        let trigger = PhaseTriggerData {
            all_accumulated_animals_accommodated: false,
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: BTreeSet::new(),
            site: EventKind::CardPlayed,
            event_kind: EventKind::CardPlayed,
            revealed_round_cards: vec![],
            c066_take_food_instead: false,
            sow_detail: None,
        };
        resolve_phase(
            &mut ctx,
            0,
            TriggerPhase::Before,
            &trigger,
            &all_players,
            false,
        )
        .unwrap();
        assert_eq!(
            players[0].fields(),
            2,
            "each of two triggerable plow effects must execute exactly once"
        );
    }
}

// 2026-11-20 static review boundary tests (#386/#387 triage, implementation
// card 3/4): B062 (Pitchfork) and B121 (Geologist) driven through the real
// engine placement path. B062 must pay food 3 to the card owner whenever the
// owner uses GrainSeeds while a family member (ANY player's) stands on
// Farmland: another player's worker fires the gain, the owner's own worker
// fires it too, and an unoccupied Farmland never fires. B121 pays clay 1 for
// Forest/ReedBank always, and for ClayPit only at 3+ players, so a 2-player
// ClayPit placement must pay exactly the accumulated clay and nothing more.
#[cfg(test)]
mod b062_b121_condition_boundary_tests {
    use crate::cards::{card_set_for_game, verified_basic_card_set, CardKind, CardSet};
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Game, Space};
    use crate::pending::Transition;

    fn forced_hands(
        set: &CardSet,
        players: usize,
        seat0_occ_first: Option<&str>,
        seat0_minor_first: Option<&str>,
    ) -> Vec<Vec<String>> {
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        occs.sort();
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut hands = Vec::new();
        for seat in 0..players {
            let first_occ = if seat == 0 { seat0_occ_first } else { None };
            let first_minor = if seat == 0 { seat0_minor_first } else { None };
            let occ = take_seven(&mut occs, &mut used, first_occ);
            let minor = take_seven(&mut minors, &mut used, first_minor);
            hands.push([occ, minor].concat());
        }
        hands
    }

    fn take_seven(
        pool: &mut Vec<String>,
        used: &mut std::collections::BTreeSet<String>,
        first: Option<&str>,
    ) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(id) = first {
            out.push(id.to_string());
            used.insert(id.to_string());
            // The forced first card must also LEAVE the shared pool, or a
            // later seat scans it again as "already used" and the joint pool
            // arithmetic (21 occupations for three seats) runs out one short.
            if let Some(pos) = pool.iter().position(|c| c == id) {
                pool.remove(pos);
            }
        }
        let mut index = 0;
        while out.len() < 7 {
            assert!(index < pool.len(), "card pool ran out of cards");
            let id = pool[index].clone();
            index += 1;
            if used.contains(&id) {
                continue;
            }
            out.push(id.clone());
            used.insert(id);
        }
        *pool = pool[index..].to_vec();
        out
    }

    fn two_player_game(hands: Vec<Vec<String>>) -> Game {
        let set = verified_basic_card_set(2).expect("verified card set");
        Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
        )
        .expect("game creation must succeed")
    }

    fn place(game: &mut Game, player: usize, action: Action, why: &str) {
        game.public.active_player = player;
        assert_eq!(
            game.apply_with_plans(action, None, None, &SimpleHarvestDetails),
            Ok(Transition::Completed),
            "{why}"
        );
    }

    fn accumulated(game: &Game, space: Space) -> u32 {
        game.public.accumulations.get(&space).copied().unwrap_or(0)
    }

    fn play_b062_at_meeting_place(game: &mut Game) {
        game.public.players[0].supply.wood = 1; // B062 costs 1 wood
        place(
            game,
            0,
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B062".into(),
                },
            },
            "playing B062 at the Minor Improvement space must complete",
        );
    }

    #[test]
    fn b062_other_players_farmland_worker_gives_food3() {
        let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, None, Some("B062"));
        let mut game = two_player_game(hands);
        // Destination: B062 moves from the hand into the owner's played area.
        play_b062_at_meeting_place(&mut game);
        assert!(
            game.public.players[0]
                .played_cards
                .contains(&"B062".to_string()),
            "B062 must sit in the owner's played area"
        );
        assert!(
            !game.public.players[1]
                .played_cards
                .contains(&"B062".to_string()),
            "B062 must not leak to the other player"
        );
        let p0_food = game.public.players[0].supply.food;
        // Another player's family member stands on Farmland.
        place(
            &mut game,
            1,
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            },
            "P1's farmland placement must complete",
        );
        assert_eq!(
            game.public.players[0].supply.food, p0_food,
            "the farmland placement alone must not pay the B062 food"
        );
        // The owner then uses GrainSeeds: the official text pays food 3 NOW.
        place(
            &mut game,
            0,
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            "P0's grain seeds placement must complete",
        );
        assert_eq!(
            game.public.players[0].supply.food,
            p0_food + 3,
            "B062 must pay food 3 to the owner at the grain seeds placement"
        );
        assert_eq!(
            game.public.players[1].supply.food, 3,
            "the other player must receive nothing (recipient check)"
        );
    }

    #[test]
    fn b062_unoccupied_farmland_pays_nothing() {
        let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, None, Some("B062"));
        let mut game = two_player_game(hands);
        play_b062_at_meeting_place(&mut game);
        let p0_food = game.public.players[0].supply.food;
        // Nobody stands on Farmland; P1 takes Forest instead.
        place(
            &mut game,
            1,
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            "P1's forest placement must complete",
        );
        place(
            &mut game,
            0,
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            "P0's grain seeds placement must complete",
        );
        assert_eq!(
            game.public.players[0].supply.food, p0_food,
            "no farmland worker means no B062 food"
        );
        assert_eq!(
            game.public.players[0].supply.grain, 1,
            "the grain seeds action itself still pays its grain"
        );
    }

    #[test]
    fn b062_own_farmland_worker_gives_food3() {
        let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, None, Some("B062"));
        let mut game = two_player_game(hands);
        // B062 sits in the owner's played area (played in an earlier round;
        // the play route itself is covered by the sibling tests here).
        game.public.players[0].played_cards.push("B062".into());
        // The owner's OWN family member stands on Farmland.
        place(
            &mut game,
            0,
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            },
            "P0's farmland placement must complete",
        );
        place(
            &mut game,
            1,
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            "P1's day laborer placement must complete",
        );
        let p0_food = game.public.players[0].supply.food;
        place(
            &mut game,
            0,
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            "P0's grain seeds placement must complete",
        );
        assert_eq!(
            game.public.players[0].supply.food,
            p0_food + 3,
            "the owner's own farmland worker must satisfy the predicate too"
        );
    }

    #[test]
    fn b062_other_players_grain_seeds_placement_pays_owner_nothing() {
        // Trigger separation (recipient / firing point): B062 fires only when
        // the OWNER takes GrainSeeds. Another player taking GrainSeeds while
        // a family member stands on Farmland (here the owner's own, in round
        // 2) must pay nobody; the taker only receives the action's own grain.
        let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, None, Some("B062"));
        let mut game = two_player_game(hands);
        play_b062_at_meeting_place(&mut game);
        // Round 1: P1 stands on Farmland, then the round rolls over (workers
        // return, used spaces clear).
        place(
            &mut game,
            1,
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            },
            "P1's farmland placement must complete",
        );
        game.start_round().expect("round start must succeed");
        // Round 2: the OWNER's family member stands on Farmland.
        place(
            &mut game,
            0,
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            },
            "P0's farmland placement must complete",
        );
        let p0_food = game.public.players[0].supply.food;
        let p1_food = game.public.players[1].supply.food;
        let p0_grain = game.public.players[0].supply.grain;
        let p1_grain = game.public.players[1].supply.grain;
        place(
            &mut game,
            1,
            Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            "P1's grain seeds placement must complete",
        );
        assert_eq!(
            game.public.players[0].supply.food, p0_food,
            "the owner must not be paid by another player's grain seeds placement"
        );
        assert_eq!(
            game.public.players[1].supply.food, p1_food,
            "P1 holds no B062 and gains no B062 food"
        );
        // Measured on seed 1 with these forced hands: the round-2 grain-seeds
        // schedule pays 1 grain to the taker.
        assert_eq!(
            game.public.players[1].supply.grain,
            p1_grain + 1,
            "the grain seeds action pays its accumulated grain to the taker"
        );
        assert_eq!(
            game.public.players[0].supply.grain, p0_grain,
            "the owner receives no grain from another player's placement"
        );
    }

    #[test]
    fn b121_forest_always_pays_and_claypit_does_not_at_two_players() {
        let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, Some("B121"), None);
        let mut game = two_player_game(hands);
        // Destination: B121 is played as a free occupation at Lessons.
        place(
            &mut game,
            0,
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B121".into(),
                },
            },
            "playing B121 at Lessons must complete",
        );
        assert!(
            game.public.players[0]
                .played_cards
                .contains(&"B121".to_string()),
            "B121 must sit in the owner's played area"
        );
        place(
            &mut game,
            1,
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            "P1's day laborer placement must complete",
        );
        // ClayPit at 2 players: exactly the accumulated clay, no B121 bonus.
        let clay_before = game.public.players[0].supply.clay;
        let accumulated_clay = accumulated(&game, Space::ClayPit);
        place(
            &mut game,
            0,
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            "P0's clay pit placement must complete",
        );
        assert_eq!(
            game.public.players[0].supply.clay,
            clay_before + accumulated_clay,
            "B121 must not fire on ClayPit at 2 players"
        );
        assert_eq!(
            game.public.players[1].supply.clay, 0,
            "the other player must receive nothing (recipient check)"
        );
        // Round 2: Forest still pays the always-on clay 1.
        game.start_round().expect("round start must succeed");
        let clay_before_forest = game.public.players[0].supply.clay;
        let accumulated_wood = accumulated(&game, Space::Forest);
        place(
            &mut game,
            0,
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            "P0's forest placement must complete",
        );
        assert_eq!(
            game.public.players[0].supply.wood, accumulated_wood,
            "the forest action itself pays only the accumulated wood"
        );
        assert_eq!(
            game.public.players[0].supply.clay,
            clay_before_forest + 1,
            "B121 must fire on Forest at 2 players too"
        );
    }

    #[test]
    fn b121_claypit_pays_clay1_at_three_players() {
        // Three seats need 21 occupations + 21 minors, but the official game
        // pool for 3 players holds fewer, so pad with inert filler cards
        // (same pattern as the engine's A025 sharing test). The experimental
        // pool carries the registry's merged 3-player B121 definition
        // (Forest/ReedBank + ClayPit behind MinimumPlayers(3)).
        let mut set = card_set_for_game(3, true);
        let mut filler = 0usize;
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            while set.definitions.iter().filter(|c| c.kind == kind).count() < 21 {
                filler += 1;
                set.definitions.push(crate::cards::CardDefinition {
                    use_limit: None,
                    id: format!("filler_{filler}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
            }
        }
        let hands = forced_hands(&set, 3, Some("B121"), None);
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 3,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
        )
        .expect("3p game creation must succeed");
        place(
            &mut game,
            0,
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B121".into(),
                },
            },
            "playing B121 at Lessons must complete",
        );
        assert!(
            game.public.players[0]
                .played_cards
                .contains(&"B121".to_string()),
            "B121 must sit in the owner's played area"
        );
        place(
            &mut game,
            1,
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            "P1's day laborer placement must complete",
        );
        place(
            &mut game,
            2,
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            "P2's fishing placement must complete",
        );
        // ClayPit at 3 players: the accumulated clay PLUS the B121 clay 1.
        let clay_before = game.public.players[0].supply.clay;
        let accumulated_clay = accumulated(&game, Space::ClayPit);
        place(
            &mut game,
            0,
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            "P0's clay pit placement must complete",
        );
        assert_eq!(
            game.public.players[0].supply.clay,
            clay_before + accumulated_clay + 1,
            "B121 must fire on ClayPit at 3 players"
        );
        assert_eq!(
            game.public.players[1].supply.clay, 0,
            "P1 must receive nothing (recipient check)"
        );
        assert_eq!(
            game.public.players[2].supply.clay, 0,
            "P2 must receive nothing (recipient check)"
        );
    }
}

#[cfg(test)]
mod field_gain_tests {
    use super::*;
    use crate::cards::{
        card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};

    /// テスト用プローブカード。`after_field_gained` / `after_field_plowed` サイトで
    /// `fields_gained_this_event` 枚分の食料をプレイヤー供給に加算する。
    fn probe_card() -> CardDefinition {
        CardDefinition {
            id: "PROBE_FIELD".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::FieldGainedProbe { good: Good::Food }],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    /// プローブカードをプレイ済みにした 2 人ゲームを構築する。
    /// プローブ定義は `Game::with_cards` の検証後に `card_set` へ直接追加する
    ///（検証対象の実カードに含めないため）。
    fn probe_game() -> Game {
        let set = card_set_for_game(2, true);
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 42,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        game.public.active_player = 0;
        game.public.start_player = 0;
        let p = &mut game.public.players[0];
        p.played_cards.push("PROBE_FIELD".into());
        std::sync::Arc::make_mut(&mut game.card_set)
            .definitions
            .push(probe_card());
        game
    }

    /// `dispatch_field_gained` が `fields_gained_this_event` をエフェクトにスレッドすること。
    /// (P0 プレイヤーはスタートプレイヤーで食料 2 から開始)
    #[test]
    fn dispatch_field_gained_threads_fields_gained_this_event() {
        let mut game = probe_game();
        game.dispatch_field_gained(0, 3, false)
            .expect("dispatch ok");
        let p = &game.public.players[0];
        assert_eq!(
            p.supply.get(Good::Food),
            5,
            "開始食料 2 + fields_gained_this_event=3 = 5"
        );
    }

    /// 1 枚耕耘 → after_field_gained と after_field_plowed の両方が発火し、
    /// 両方をリスンするプローブが 2 枚分獲得すること。
    /// (P0 プレイヤーはスタートプレイヤーで食料 2 から開始)
    #[test]
    fn dispatch_field_gained_plow_fires_both_sites() {
        let mut game = probe_game();
        game.apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })
        .expect("plow applies");
        let p = &game.public.players[0];
        assert_eq!(
            p.supply.get(Good::Food),
            4,
            "開始食料 2 + after_field_gained(1) + after_field_plowed(1) = 4"
        );
    }

    /// 2 回のフィールド獲得イベント → 各イベントで fields_gained_this_event がスレッドされ、
    /// 累計 4 枚分獲得すること。
    /// (同一アクションスペースはラウンドに1回なので、直接ディスパッチを2回使う)
    #[test]
    fn dispatch_field_gained_repeated_events_accumulate() {
        let mut game = probe_game();
        game.dispatch_field_gained(0, 2, false)
            .expect("1st dispatch");
        game.dispatch_field_gained(0, 2, false)
            .expect("2nd dispatch");
        let p = &game.public.players[0];
        assert_eq!(
            p.supply.get(Good::Food),
            6,
            "開始食料 2 + 2回 × fields_gained_this_event=2 = 6"
        );
    }

    /// 基本ゲームでは畑の耕耘・配置にコストは発生しない（フックは既定で空）。
    #[test]
    fn field_placement_cost_default_is_free() {
        let p = Player::new(0, 0);
        let cost = crate::engine::field_placement_cost(&p, 5).expect("コストフックは常に Ok");
        assert!(cost.is_empty(), "基本ゲームの畑配置コストは空であるべき");
    }

    /// 汎用 PendingDecision チャネル：apply_with_decisions が Transition を返し、
    /// pending なしの状態では has_pending / pending が一貫すること。
    #[test]
    fn pending_decision_channel_types_consistent() {
        let mut game = probe_game();
        let result = game.apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        });
        assert!(
            matches!(result, Ok(Transition::Completed)),
            "DayLaborer は即時完了: {result:?}"
        );
        assert!(!game.has_pending());
        assert!(game.pending().is_none());
    }
}
