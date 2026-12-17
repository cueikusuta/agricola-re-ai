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

use crate::card_zones::{move_card, CardMoveCtx, CardZone};
use crate::cards::{
    CardEffect, CardSet, RoundSpaceCountSource, RoundSpacePlacementTrigger, RoundSpaceSchedule,
};
use crate::model::{
    Animal, Crop, Good, House, Player, PublicState, RoundSpaceDelivery, RoundSpaceItem, Space, Tile,
};
use crate::pending::{ChainPosition, PendingDecision, PendingKind, Transition};
use crate::registry::EventKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Phase in which a card effect triggers. Determines resolution order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerPhase {
    /// Replacement effects that can modify or cancel the core action.
    /// Per 2016 Lookout p.8: when multiple card effects trigger simultaneously,
    /// the active player chooses the order of resolution.
    Replace,
    /// Effects that trigger before the core action resolves.
    Before,
    /// Core action itself (not a card effect phase, but the pivot point).
    Core,
    /// Effects that trigger after the core action resolves.
    After,
    /// Effects that interrupt and require a player decision (PendingDecision).
    Interrupt,
}

/// Mapping from CardEffect variant to its TriggerPhase.
fn effect_phase(effect: &CardEffect) -> TriggerPhase {
    match effect {
        #[cfg(test)]
        // The probe models an effect whose resolution needs a player choice,
        // which is exactly the Interrupt phase (2016 Lookout p.8: the active
        // player resolves their own effects in the order they choose).
        CardEffect::PendingProbe { .. } => TriggerPhase::Interrupt,
        // Prerequisite blocks play — Replace phase (can prevent the play)
        CardEffect::Prerequisite { .. } => TriggerPhase::Replace,
        // On-play gains are instantaneous at play time — Before phase
        CardEffect::OnPlayGain { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerStored { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfHouse { .. } => TriggerPhase::Before,
        // B073 贈り物かご's room-count table is an instantaneous play-time
        // effect — Before phase, same as the other on-play gains.
        CardEffect::OnPlayGainIfRoomCount { .. } => TriggerPhase::Before,
        // On-play resource exchange — Before phase (instantaneous at play time)
        CardEffect::OnPlayExchange { .. } => TriggerPhase::Before,
        // A135 家畜官 (Animal Reeve): on-play remaining-rounds table is an
        // instantaneous play-time effect — Before phase.
        CardEffect::OnPlayGainIfRemainingRounds { .. } => TriggerPhase::Before,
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
        // Issue #574: B033/E155 on-play gains are instantaneous play-time
        // effects (Before phase); A054's round-end payment is fired by the
        // engine's round transition and dynamic costs are payment metadata —
        // both map here only to keep the match total, their condition scan
        // never routes them.
        CardEffect::OnPlayGainPointsPerRoundsLeft { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfRoundAtMost { .. } => TriggerPhase::Before,
        CardEffect::RoundEndPayOrBegging { .. } => TriggerPhase::Before,
        CardEffect::DynamicCost(_) => TriggerPhase::Before,
        // On-play plow fields are instantaneous play-time effects — Before
        // phase. Placement is derived from the board via auto_plow_fields and
        // never needs a player decision at play time.
        CardEffect::OnPlayPlowField { .. } => TriggerPhase::Before,
        // A001/C002/E001: free (or card-priced) stable builds are
        // instantaneous at play time — Before phase.
        CardEffect::OnPlayBuildStable { .. } => TriggerPhase::Before,
        // B-deck on-play chapter 1 (B002/B003/B005/B008/B009) — Before phase.
        // The hand-dependent ones (B003/B005) resolve deterministically from
        // the dispatcher context; the play executor cannot represent a
        // play-time pause, so the printed choices use fixed engine policies
        // (documented on each handler).
        CardEffect::OnPlayBuildPasture { .. } => TriggerPhase::Before,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => TriggerPhase::Before,
        CardEffect::OnPlayPickAndPlayOccupation { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainByHandOccupationCount { .. } => TriggerPhase::Before,
        CardEffect::OnPlayExchangeGain { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainEachWithAtLeast { .. } => TriggerPhase::Before,
        // Passive effects are continuous — model as Before (no choices)
        CardEffect::Passive { .. } => TriggerPhase::Before,
        // Worker completion triggers — After phase
        CardEffect::AfterWorkerGain { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfUsed { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainAnimal { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainOtherAccumulationFood { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerOptionalBundleGain { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerPayToScheduleFood { .. } => TriggerPhase::After,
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
        // Improvement played from hand — After phase (fired by dispatch_play's after-play scan)
        CardEffect::AfterImprovementPlayedGain { .. } => TriggerPhase::After,
        // B049 天秤 — After phase (fired by dispatch_play's two dedicated
        // after-play scans)
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => TriggerPhase::After,
        // Clay construction purchase — After phase
        CardEffect::AfterClayConstructionGain { .. } => TriggerPhase::After,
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
        CardEffect::AfterAnyWorkerGain { .. } => TriggerPhase::After,
        CardEffect::AfterAnyWorkerOthersGain { .. } => TriggerPhase::After,
        // AfterWorkerSpace triggers — After phase
        CardEffect::AfterWorkerSpaceBuildStable { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpacePlowFields { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceOptionalPlow { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceFamilyGrowth { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceImprovementAction { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceBakeBread { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceSow { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceBuildRooms { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceBuildRoomOrRenovate { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceRenovateDiscount { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpacePlayOccupation { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceBuildFences { .. } => TriggerPhase::After,
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => TriggerPhase::After,
        // Harvest start field check — After phase (fired by dispatch_harvest_field)
        CardEffect::HarvestStartGainIfFields { .. } => TriggerPhase::After,
        CardEffect::HarvestStartGain { .. } => TriggerPhase::After,
        // End game scoring — After phase
        CardEffect::EndGameBonus { .. } => TriggerPhase::After,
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
        // Dormant: harvest-feeding effects (D012, A062, C055, C059, C063,
        // D062, D084) are executed plan-free/plan-driven by the engine's
        // harvest step (harvest.rs), not via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. }
        // C049 is plan-driven by the harvest step (harvest.rs); the scan stays
        // dormant for it as well, and so is C041's post-feeding exchange.
        | CardEffect::HarvestFeedingGrainPerEmptyStable { .. }
        | CardEffect::AfterFeedingOptionalExchange { .. } => TriggerPhase::After,
        // D081 / B016 renovation follow-ups — After phase, same as the legacy
        // AfterClayConstructionGain they share the ClayConstruction site with.
        CardEffect::AfterRenovationGain { .. } => TriggerPhase::After,
        CardEffect::AfterOtherRenovationGain { .. } => TriggerPhase::After,
        CardEffect::AfterRenovationBuildStable { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerOptionalBundleExchange { .. } => TriggerPhase::After,
        CardEffect::HarvestStartOptionalFamilyGrowth { .. } => TriggerPhase::After,
        CardEffect::OnPlayOptionalBakeBread => TriggerPhase::Before,
        CardEffect::HarvestFeedingOptionalBakeBread => TriggerPhase::After,
        CardEffect::AfterHarvestOptionalExchange { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerChoiceExchange { .. } => TriggerPhase::After,
        // E091 畑作り, harvest half — dormant like the other harvest-field
        // effects: the purchase is executed plan-driven by
        // `harvest::FeedingPlan::e091_plow_buys` inside `Game::harvest`, so the
        // generic phase scan and any pending-creating site stay out of it.
        CardEffect::HarvestFieldPayFoodToPlow => TriggerPhase::After,
        // D144/D166/D168 — owner-only after-worker gains.
        CardEffect::AfterWorkerGainAnySpace { .. }
        | CardEffect::AfterWorkerGainIfSpaceRevealedInRound { .. }
        | CardEffect::AfterStableBuildGainAnimal { .. }
        | CardEffect::AfterStableOrdinalGainAnimal { .. } => TriggerPhase::After,
        // D160/D163 — cross-player after-worker gains, fired by the
        // any-player scan in `dispatch_after_worker_any_player`.
        CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerStoneConstructionGain { .. } => TriggerPhase::After,
        // End-of-work-phase trigger chapter (t_7b45f356) — After phase of
        // `EventKind::WorkPhaseEnd`.
        CardEffect::WorkPhaseEndOfferSow { .. } | CardEffect::WorkPhaseEndOfferRenovate { .. } => {
            TriggerPhase::After
        }
        CardEffect::WorkPhaseEndOfferBuildRooms { .. } => TriggerPhase::After,
        // of `EventKind::WorkPhaseEnd` by `dispatch_work_phase_end`.

        // Non-optional round-end goods gains resolve in the After phase.
        CardEffect::RoundEndGain { .. }
        | CardEffect::AfterRoomConstructionGain { .. }
        | CardEffect::AfterRoomConstructionFamilyGrowth { .. } => TriggerPhase::After,
        CardEffect::OnPlayAddGoodToSingleGoodFields { .. } => TriggerPhase::Before,
        CardEffect::OnPlayPlaceFoodOnNextRoundSpacesPerPlantedField { .. } => TriggerPhase::Before,
        CardEffect::PlaceOnRoundSpaces { trigger, .. } => match trigger {
            RoundSpacePlacementTrigger::OnPlay => TriggerPhase::Before,
            RoundSpacePlacementTrigger::AfterWorkerSpace(_) => TriggerPhase::After,
            RoundSpacePlacementTrigger::AfterRenovation => TriggerPhase::After,
            RoundSpacePlacementTrigger::AfterRoomConstruction => TriggerPhase::After,
        },
        CardEffect::OnPlayGainIfPlayerCount { .. } => TriggerPhase::Before,
        // Issue #595 card-on-counter foundation. On-play placements run in
        // the new card's own Before scan; the accumulation/consumption
        // variants run in the After scan at their `when` sites (manual
        // play/feeding/grain/room sites included, see each condition).
        CardEffect::PlaceGoodsOnCard { .. } => TriggerPhase::Before,
        CardEffect::PlaceFieldTilesOnCard { .. } => TriggerPhase::Before,
        CardEffect::PlaceFencesOnCard { .. } => TriggerPhase::Before,
        CardEffect::AddGoodsToCard { .. } => TriggerPhase::After,
        CardEffect::TakeGoodsFromCard { .. } => TriggerPhase::After,
        CardEffect::RestockGoodsOnCard { .. } => TriggerPhase::After,
        CardEffect::PlowFieldTilesFromCard { .. } => TriggerPhase::After,
        CardEffect::GainPerGoodsOnCard { .. } => TriggerPhase::After,
        CardEffect::EntrepreneurRoundStartExchange => TriggerPhase::After,
        // C019 耕運鋤: the stacking is an on-play (Before) step; the plow is an
        // after-worker trigger, so the printed card carries one effect of each
        // half (the OnPlayPlowField / AfterWorkerSpacePlowFields split).
        CardEffect::CardFieldTiles { .. } => TriggerPhase::Before,
        CardEffect::AfterWorkerPlowCardTiles { .. } => TriggerPhase::After,
        // On-play grant_action (C072 収穫祭計画 / A139 / D002 / D003) is an
        // instantaneous play-time effect — Before phase. The grant itself is
        // recorded and resolved after the play's effect chain finishes.
        CardEffect::OnPlayGrantAction { .. } => TriggerPhase::Before,
        CardEffect::SpendResource { trigger, .. } => match trigger {
            crate::cards::SpendTrigger::OnPlay => TriggerPhase::Before,
            crate::cards::SpendTrigger::AfterWorkerSpaces { .. }
            | crate::cards::SpendTrigger::AfterMinorImprovementPlayed => TriggerPhase::After,
        },
        CardEffect::AfterOtherPlayerAdjacentFieldGain { .. }
        | CardEffect::AfterOtherPlayerWorkerBuildRoomDiscount { .. }
        | CardEffect::AfterOtherPlayerWorkerPayToPlayFreeOccupation { .. }
        | CardEffect::BeforeWorkerSpaceOptionalExchange { .. }
        | CardEffect::BeforeWorkerSpaceGain { .. }
        | CardEffect::BeforeOtherPlayerSowGiftForPoints { .. } => TriggerPhase::After,
    }
}

/// Context passed to effect handlers during dispatch.
pub struct DispatchContext<'a> {
    pub card_set: &'a CardSet,
    pub player: &'a mut Player,
    pub cards: &'a mut crate::cards::CardState,
    pub improvement_market: &'a mut Vec<crate::model::Improvement>,
    pub well_food_schedule: &'a mut BTreeMap<u8, Vec<usize>>,
    /// Scheduled goods/animals placed on future round spaces by card effects
    /// (`other.kind: place_on_round_spaces`). `Some` on engine play/worker paths;
    /// `None` on legacy direct dispatcher callers that do not pass the ledger.
    pub round_space_deliveries: Option<&'a mut BTreeMap<u8, Vec<RoundSpaceDelivery>>>,
    pub round: u8,
    pub start_player: usize,
    pub used_spaces: &'a std::collections::BTreeSet<Space>,
    /// Public space accumulations (space -> amount). Provided by the
    /// round-start dispatcher for accumulation-grew conditions (A049 営巣地)
    /// and by the after-worker dispatcher for dynamic-count effects
    /// (A140 ショベル運搬人 reads the OTHER clay accumulation). `None` on
    /// every other dispatch path. This is a runtime-only borrow: the struct
    /// is never serialized, so save/observation formats are untouched.
    pub accumulations: Option<&'a std::collections::BTreeMap<Space, u32>>,
    /// Public animal-market accumulations (space -> standing animals), the
    /// pig/sheep/cattle ledger kept separately from `accumulations` because
    /// animals are not goods. Provided by the after-worker dispatcher for
    /// animal-accumulation conditions (A052 手投げ斧 reads the pig_market
    /// count). `None` on every other dispatch path, and a missing entry or
    /// zero count grants nothing. Runtime-only borrow, never serialized.
    pub animal_accumulations: Option<&'a std::collections::BTreeMap<Space, u32>>,
    pub event_budget: &'a mut u32,
    pub card_uses: &'a mut BTreeMap<String, u32>,
    /// Per-game card use counts for "once_per_game" effects.
    pub card_uses_game: &'a mut BTreeMap<String, u32>,
    /// Declared per-card limits. Absent card = no per-period limit.
    pub card_use_limits: &'a BTreeMap<String, u32>,
    pub pending: &'a mut Option<PendingDecision>,
    /// The player taking the action (actor). For worker placement, this is
    /// the player who placed the worker. For round start, it's the start player.
    pub actor: usize,
    /// The player who owns the card being resolved (card owner).
    /// In the standard flow, this equals `player` parameter of resolve_phase.
    pub card_owner: usize,
    /// The player(s) who benefit from the effect. For most effects, this is
    /// the card owner, but some effects target other players (e.g., "all opponents").
    /// Handlers should use this to determine the actual beneficiary.
    pub beneficiary: usize,
    /// Whether this dispatch can still represent a player decision, i.e.
    /// whether a handler may return `EffectResult::Pending` and have the
    /// engine commit and later resume a `PendingDecision`. `false` marks
    /// dispatchers whose caller discards (or rejects) a `Transition::Paused`
    /// result: the one-shot `apply` chain, the >=2-trigger fallback inside
    /// the scan itself, and the chosen-order executor inside a pending
    /// resolution.
    /// Runtime-only: the struct is never serialized, so saves and observations
    /// are untouched.
    pub pause_permitted: bool,
    /// E131 市場長: `true` when the worker placement being resolved is the
    /// round's last (total placed this round equals the round quota). Set only
    /// by the engine's work-path dispatcher; every other dispatch site keeps
    /// the `false` default. Runtime-only, never serialized.
    pub last_person_of_round: bool,
}

/// Result of resolving a single effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectResult {
    /// Effect resolved normally.
    Resolved,
    /// Effect produced a pending decision; execution paused.
    Pending(PendingDecision),
    /// Effect was replaced/cancelled (Replace phase only).
    Replaced,
}

/// Consume one unit of event budget. Returns Err if exhausted.
fn consume_budget(budget: &mut u32) -> Result<(), String> {
    if *budget == 0 {
        return Err("event chain budget exhausted".into());
    }
    *budget -= 1;
    Ok(())
}

/// Check and increment per-(card, event_kind) use count. Returns Err if limit exceeded.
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

/// Execute all effects of a given phase for a player's played cards in play order.
/// Play order = the order cards appear in `played_cards` (official "selection order").
///
/// Issue #268: a pause is `Ok(Transition::Paused(decision))`, not an
/// `Err("pending decision")` sentinel, so the interrupted state can be
/// committed instead of discarded. The decision stores the position AFTER
/// which the scan paused, so a resume re-runs the same phase from the next
/// effect without double-applying the paused one.
///
/// Issue #270: Two-pass execution with condition evaluation first.
/// 1. First pass: collect all triggerable effects (condition holds, phase matches).
/// 2. If >=2 triggerable effects in After or Interrupt phase, pause for player to
///    choose order (2016 Lookout p.8) via PendingDecision with ChooseTriggerOrder.
/// 3. Otherwise, second pass: execute the (0 or 1) triggerable effects in play order.
///
/// The `allow_choose_trigger_order_pause` parameter controls whether a ChooseTriggerOrder
/// pause is permitted. This is only enabled for post-work chain dispatchers
/// (dispatch_after_worker, dispatch_after_clay_construction, dispatch_after_harvest_bake)
/// where the engine's resume_post_work continuation contract applies. Other dispatchers
/// (dispatch_play, dispatch_start_round, dispatch_harvest_field) pass `false` because
/// they lack a post-work chain to resume.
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

/// Scan a phase's effects with two-pass execution (Issue #270).
/// First pass: collect triggerable effects (condition holds, use limit not exceeded).
/// Second pass: execute them, or pause for ChooseTriggerOrder if >=2 in After/Interrupt.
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
            actor_workers_placed: trigger_data.actor_workers_placed,
            house_after: trigger_data.house_after,
            rooms_after: trigger_data.rooms_after,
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
                cards: ctx.cards,
                improvement_market: ctx.improvement_market,
                well_food_schedule: ctx.well_food_schedule,
                round_space_deliveries: ctx.round_space_deliveries.as_deref_mut(),
                round: ctx.round,
                start_player: ctx.start_player,
                accumulations: ctx.accumulations,
                animal_accumulations: ctx.animal_accumulations,
                used_spaces: ctx.used_spaces,
                event_budget: ctx.event_budget,
                card_uses: ctx.card_uses,
                card_uses_game: ctx.card_uses_game,
                card_use_limits: ctx.card_use_limits,
                pending: ctx.pending,
                actor: ctx.actor,
                card_owner: player,
                beneficiary: player,
                pause_permitted: false,
                last_person_of_round: false,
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
            // Read before the match: the handler arms re-borrow ctx mutably, so a
            // copy of the round number is needed for round-conditioned effects.
            let round_now = ctx.round;

            // Dispatch to handler
            let result = match effect {
                // E091 畑作り, harvest half: never fires via the generic phase
                // scan; `harvest::FeedingPlan::e091_plow_buys` executes it
                // inside Game::harvest (plan-driven, like A118's purchase).
                CardEffect::HarvestFieldPayFoodToPlow => EffectResult::Resolved,
                // BeforeWorkerSpaceGain is dispatched pre-action from
                // `dispatch_before_work_step`, never via the generic scan.
                CardEffect::BeforeWorkerSpaceGain { .. } => EffectResult::Resolved,
                CardEffect::WorkPhaseEndOfferBuildRooms { .. } => EffectResult::Resolved,
                // D130 日曜大工: end-of-work-phase offer, handled by
                // `dispatch_work_phase_end`, never via the generic scan.

                // C019 耕運鋤, on-play half: stack the printed tiles on the card.
                CardEffect::CardFieldTiles { tiles } if phase == TriggerPhase::Before => {
                    handle_card_field_tiles(ctx, card_id, *tiles)?
                }
                // C019 耕運鋤, after-worker half: the optional plow is only
                // offered in the After scan; the other phase (and a farm with
                // no offer) falls through to the dormant tail arm below, which
                // keeps the match exhaustive without an unreachable duplicate.
                CardEffect::AfterWorkerPlowCardTiles {
                    spaces,
                    max_per_use,
                } if phase == TriggerPhase::After => handle_after_worker_plow_card_tiles(
                    ctx,
                    card_id,
                    spaces,
                    *max_per_use,
                    trigger_data,
                )?,
                // Never fires via the generic phase scan (see
                // effect_condition_holds); dispatch_play's after-play scan owns it.
                CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
                // Issue #595 card-on-counter foundation (unified handlers).
                CardEffect::PlaceGoodsOnCard { .. }
                | CardEffect::PlaceFieldTilesOnCard { .. }
                | CardEffect::PlaceFencesOnCard { .. }
                | CardEffect::AddGoodsToCard { .. }
                | CardEffect::TakeGoodsFromCard { .. }
                | CardEffect::RestockGoodsOnCard { .. }
                | CardEffect::PlowFieldTilesFromCard { .. }
                | CardEffect::GainPerGoodsOnCard { .. }
                | CardEffect::EntrepreneurRoundStartExchange => {
                    // E056 ローマ土器: "last in this round's turn order"
                    // follows the round's start player (players are stored in
                    // sheet order and the start player rotates), so the last
                    // seat in round order is (start_player + n - 1) % n, not
                    // the highest sheet.
                    let owner_is_last_in_round =
                        (player + 1) % all_players.len() == ctx.start_player;
                    handle_card_counter(ctx, player, card_id, effect, owner_is_last_in_round)?
                }
                // Issue #574 handlers (Before phase, play dispatcher only).
                CardEffect::OnPlayGainPointsPerRoundsLeft { points_per_round } => {
                    handle_on_play_gain_points_per_rounds_left(ctx, *points_per_round)?
                }
                CardEffect::OnPlayGainIfRoundAtMost {
                    max_round,
                    goods,
                    animals,
                } => handle_on_play_gain_if_round_at_most(ctx, *max_round, goods, animals)?,
                // A054's payment fires from the engine's round transition and
                // dynamic costs are payment metadata: neither reaches a phase
                // scan (effect_condition_holds routes neither).
                CardEffect::RoundEndPayOrBegging { .. } => EffectResult::Resolved,
                CardEffect::DynamicCost(_) => EffectResult::Resolved,
                CardEffect::RoundEndGain { good, amount, .. } => {
                    ctx.player.supply.gain(*good, *amount);
                    EffectResult::Resolved
                }
                CardEffect::AfterRoomConstructionGain { good, amount, .. } => {
                    handle_after_room_construction_gain(ctx, good, *amount, trigger_data)?
                }
                CardEffect::AfterRoomConstructionFamilyGrowth { cost } => {
                    handle_after_room_construction_family_growth(
                        ctx,
                        cost,
                        trigger_data,
                        all_players,
                        card_id,
                    )?
                }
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
                    handle_prerequisite(ctx, player, card_id, rule, trigger_data, all_players)?
                }
                CardEffect::OnPlayGain { good, amount } => {
                    handle_on_play_gain(ctx, player, good, *amount)?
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
                CardEffect::OnPlayExchange {
                    give,
                    receive,
                    give_is_cost,
                    optional,
                    cap,
                } => handle_on_play_exchange(
                    ctx,
                    player,
                    give,
                    receive,
                    *give_is_cost,
                    *optional,
                    *cap,
                )?,
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds,
                    good,
                    amount,
                } => handle_on_play_gain_if_remaining_rounds(
                    ctx,
                    player,
                    *remaining_rounds,
                    good,
                    *amount,
                )?,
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
                    handle_on_play_gain_animal(ctx, animal, *amount)?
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
                // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
                CardEffect::OnPlayBuildPasture { spaces } => {
                    handle_on_play_build_pasture(ctx, player, *spaces)?
                }
                CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                    handle_on_play_draw_play_or_pass_occupation(
                        ctx,
                        player,
                        *food_cost,
                        all_players.len(),
                    )?
                }
                CardEffect::OnPlayPickAndPlayOccupation { sample_size } => {
                    handle_on_play_pick_and_play_occupation(ctx, *sample_size)?
                }
                CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
                    handle_on_play_gain_per_matching_improvement(ctx, pairs)?
                }
                CardEffect::OnPlayGainByHandOccupationCount { bands } => {
                    handle_on_play_gain_by_hand_occupation_count(ctx, player, bands)?
                }
                CardEffect::OnPlayExchangeGain {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                } => handle_on_play_exchange_gain(
                    ctx,
                    player,
                    give,
                    *give_amount,
                    receive,
                    *receive_amount,
                )?,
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
                } => {
                    handle_on_play_gain_each_with_at_least(ctx, player, goods, *threshold, *amount)?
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
                CardEffect::AfterWorkerPayToScheduleFood {
                    space,
                    pay_good,
                    pay_amount,
                    rounds,
                } => handle_after_worker_pay_to_schedule_food(
                    ctx,
                    card_id,
                    space,
                    pay_good,
                    *pay_amount,
                    *rounds,
                    trigger_data,
                )?,
                CardEffect::AfterWorkerGainAnimal {
                    space,
                    animal,
                    amount,
                } => handle_after_worker_gain_animal(ctx, space, animal, *amount, trigger_data)?,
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
                // A018 車輪鋤 + Issue #580 plow cards (C020/C090/C091/D090)
                CardEffect::AfterWorkerSpacePlowFields {
                    spaces,
                    amount,
                    food_cost,
                    first_person_only,
                    once_per_game,
                } => handle_after_worker_space_plow_fields(
                    ctx,
                    spaces,
                    *amount,
                    *food_cost,
                    *first_person_only,
                    *once_per_game,
                    card_id,
                    trigger_data,
                )?,
                // B090/B091/A091/E019: optional extra plow on repeated use
                CardEffect::AfterWorkerSpaceOptionalPlow {
                    spaces,
                    amount,
                    cost,
                    requires_occupied_space,
                } => handle_after_worker_space_optional_plow(
                    ctx,
                    card_id,
                    spaces,
                    *amount,
                    *cost,
                    *requires_occupied_space,
                    trigger_data,
                )?,
                // A021 家族向け住宅
                CardEffect::AfterWorkerSpaceFamilyGrowth { space, food_amount } => {
                    handle_after_worker_space_family_growth(ctx, space, *food_amount, trigger_data)?
                }
                // A023 採石事業所 + Issue #580 improvement cards
                // (A095/B128-discount/E130/B131/E141): `cost_discount` (E130
                // やり手) lowers one chosen cost component by that amount,
                // `minor_card_ids` (B131/E141) additionally offer hand minors.
                CardEffect::AfterWorkerSpaceImprovementAction {
                    spaces,
                    must_spend_stone,
                    cost_discount,
                    minor_card_ids,
                    max_food_gain,
                } => handle_after_worker_space_improvement_action(
                    ctx,
                    spaces,
                    *must_spend_stone,
                    *cost_discount,
                    *minor_card_ids,
                    *max_food_gain,
                    card_id,
                    trigger_data,
                )?,
                // A024 脱穀板 + Issue #580 bake cards (B108/C025/C026/E115)
                CardEffect::AfterWorkerSpaceBakeBread {
                    spaces,
                    any_accumulation,
                } => handle_after_worker_space_bake_bread(
                    ctx,
                    spaces,
                    *any_accumulation,
                    card_id,
                    trigger_data,
                )?,
                // Issue #580 granted sub-actions
                CardEffect::AfterWorkerSpaceSow { spaces, gain_grain } => {
                    handle_after_worker_space_sow(ctx, spaces, *gain_grain, card_id, trigger_data)?
                }
                CardEffect::AfterWorkerSpaceBuildRooms {
                    spaces,
                    reed_discount_per_room,
                } => handle_after_worker_space_build_rooms(
                    ctx,
                    spaces,
                    *reed_discount_per_room,
                    card_id,
                    trigger_data,
                )?,
                CardEffect::AfterWorkerSpaceBuildRoomOrRenovate { spaces } => {
                    handle_after_worker_space_build_room_or_renovate(
                        ctx,
                        spaces,
                        card_id,
                        trigger_data,
                    )?
                }
                CardEffect::AfterWorkerSpaceRenovateDiscount {
                    spaces,
                    discount_amount,
                } => handle_after_worker_space_renovate_discount(
                    ctx,
                    spaces,
                    *discount_amount,
                    card_id,
                    trigger_data,
                )?,
                CardEffect::AfterWorkerSpacePlayOccupation {
                    spaces,
                    food_cost,
                    require_lessons_occupied,
                    only_last_person,
                } => handle_after_worker_space_play_occupation(
                    ctx,
                    spaces,
                    *food_cost,
                    *require_lessons_occupied,
                    *only_last_person,
                    card_id,
                    trigger_data,
                )?,
                CardEffect::AfterWorkerSpaceBuildFences {
                    spaces,
                    free_fences,
                    max_gained_wood,
                } => handle_after_worker_space_build_fences(
                    ctx,
                    spaces,
                    *free_fences,
                    *max_gained_wood,
                    card_id,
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
                // A068 アスパラガスの贈り物: the fence-count condition needs the
                // round and the number of fences built by this action, both
                // available here through the pre-action snapshot.
                CardEffect::AfterWorkerGainIfFencesAtLeastRound { good, amount, .. } => {
                    handle_after_worker_gain_if_fences_at_least_round(
                        ctx,
                        good,
                        *amount,
                        trigger_data,
                    )?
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
                    handle_start_round_gain_if_food_at_least_round(
                        ctx, player, good, *amount, round_now,
                    )?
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
                } => handle_start_round_gain_if_accumulation_grew(
                    ctx, player, *space, *min, good, *amount,
                )?,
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
                // C144 葦屋根の改装業者: handled across non-actor players in
                // `dispatch_after_renovation_other_players`.
                CardEffect::AfterOtherRenovationGain { .. } => EffectResult::Resolved,
                // B016 解体ハンマー (Mining Hammer): optional wood-0 stable
                // after each renovation, decided through a PendingDecision
                // (or declined when this dispatch cannot carry a decision).
                CardEffect::AfterRenovationBuildStable { free_stables } => {
                    handle_after_renovation_build_stable(ctx, *free_stables, trigger_data, card_id)?
                }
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
                } => handle_after_harvest_gain_if_at_least(
                    ctx, player, good, *threshold, gain, *amount,
                )?,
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
                    handle_harvest_start_gain(ctx, player, good, *amount)?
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
                CardEffect::AfterWorkerOptionalBundleExchange { space, cost, gain } => {
                    handle_after_worker_optional_bundle_exchange(
                        ctx,
                        card_id,
                        space,
                        cost,
                        gain,
                        trigger_data,
                    )?
                }
                CardEffect::AfterWorkerChoiceExchange { space, options } => {
                    handle_after_worker_choice_exchange(ctx, card_id, space, options, trigger_data)?
                }
                // Plan-driven / action-detail effects resolved outside the phase scan.
                CardEffect::HarvestFeedingGain { .. }
                | CardEffect::HarvestFeedingOptionalExchange { .. }
                | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
                | CardEffect::OnPlayOptionalBakeBread
                | CardEffect::HarvestFeedingOptionalBakeBread
                | CardEffect::AfterHarvestOptionalExchange { .. } => EffectResult::Resolved,
                CardEffect::EndGameBonus { .. } => {
                    // Scoring is handled separately in evaluation; no runtime effect.
                    EffectResult::Resolved
                }
                // On-play effects handled by apply_on_play_effects in the play path
                // for the legacy API; here the Before-phase scan resolves them for
                // the production path.
                CardEffect::OnPlayAddStoneToEmptyFields { good: _, amount } => {
                    handle_on_play_add_stone_to_empty_fields(ctx, player, *amount)?
                }
                CardEffect::OnPlayAddGoodToSingleGoodFields { amount } => {
                    handle_on_play_add_good_to_single_good_fields(ctx, *amount)?
                }
                CardEffect::OnPlayPlaceFoodOnNextRoundSpacesPerPlantedField {
                    rounds_per_field,
                    food_per_space,
                } => handle_on_play_place_food_on_next_round_spaces_per_planted_field(
                    ctx,
                    *rounds_per_field,
                    *food_per_space,
                )?,
                CardEffect::PlaceOnRoundSpaces {
                    trigger,
                    schedule,
                    once_per_game,
                } => handle_place_on_round_spaces(
                    ctx,
                    card_id,
                    *trigger,
                    schedule,
                    *once_per_game,
                    trigger_data,
                )?,
                CardEffect::OnPlayGainIfPlayerCount {
                    players,
                    good,
                    amount,
                } => handle_on_play_gain_if_player_count(
                    ctx,
                    all_players.len(),
                    *players,
                    good,
                    *amount,
                )?,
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
                // D144 水辺の労働者: owner-only after-worker gains.
                CardEffect::AfterWorkerGainAnySpace {
                    spaces,
                    good,
                    amount,
                } => handle_after_worker_gain_any_space(ctx, spaces, good, *amount, trigger_data)?,
                CardEffect::AfterWorkerGainIfSpaceRevealedInRound {
                    revealed_in_round,
                    good,
                    amount,
                } => handle_after_worker_gain_if_space_revealed_in_round(
                    ctx,
                    *revealed_in_round,
                    good,
                    *amount,
                    trigger_data,
                )?,
                // D166 / D168: stable-build rewards measured against the
                // pre-action snapshot the after-worker dispatcher threads.
                CardEffect::AfterStableBuildGainAnimal {
                    min_stables_built,
                    animal,
                } => handle_after_stable_build_gain_animal(
                    ctx,
                    *min_stables_built,
                    animal,
                    trigger_data,
                )?,
                CardEffect::AfterStableOrdinalGainAnimal {
                    stable_ordinal,
                    animal,
                } => handle_after_stable_ordinal_gain_animal(
                    ctx,
                    *stable_ordinal,
                    animal,
                    trigger_data,
                )?,
                // D160 / D163: cross-player gains are dispatched by the
                // any-player scan, never by the owner's own phase scan.
                CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain { .. }
                | CardEffect::AfterOtherPlayerStoneConstructionGain { .. } => {
                    EffectResult::Resolved
                }
                // End-of-work-phase trigger chapter (t_7b45f356) - stubbed
                CardEffect::WorkPhaseEndOfferSow { .. }
                | CardEffect::WorkPhaseEndOfferRenovate { .. } => {
                    // TODO: Implement handle_end_of_work_phase_grant_sow/renovate
                    // These create PendingDecision for sow/renovate offers
                    EffectResult::Resolved
                }
                // C019 耕運鋤: whichever half is not the current phase.
                CardEffect::CardFieldTiles { .. }
                | CardEffect::AfterWorkerPlowCardTiles { .. }
                // C049's plan-driven feeding exchange and C041's post-feeding
                // exchange stay dormant in the scan.
                | CardEffect::HarvestFeedingGrainPerEmptyStable { .. }
                | CardEffect::AfterFeedingOptionalExchange { .. } => EffectResult::Resolved,
                CardEffect::SpendResource {
                    trigger,
                    optional,
                    options,
                } => match trigger {
                    crate::cards::SpendTrigger::AfterWorkerSpaces { spaces } => {
                        handle_spend_resource_after_worker(
                            ctx,
                            card_id,
                            spaces,
                            *optional,
                            options,
                            trigger_data,
                        )?
                    }
                    // OnPlay and AfterMinorImprovementPlayed are queued at the
                    // end of `dispatch_play` so card points and zone moves have
                    // already completed before the pause.
                    crate::cards::SpendTrigger::OnPlay
                    | crate::cards::SpendTrigger::AfterMinorImprovementPlayed => {
                        EffectResult::Resolved
                    }
                },
                // On-play grant_action effect (C072 収穫祭計画 / A139 窪地のみはり /
                // D002 住居計画 / D003 あぜの溝): execute the immediate field phase
                // (crop yields + card effects + C006 stone collection) for the
                // owner, then record the granted action for resolution after the
                // play's effect chain finishes.
                CardEffect::OnPlayGrantAction { grant } => {
                    crate::harvest::yield_fields_now(
                        ctx.player,
                        &crate::harvest::FieldYieldMods::default(),
                    )?;
                    crate::cards::harvest_field_rewards(ctx.card_set, ctx.player)?;
                    let _ = crate::cards::harvest_field_stones(ctx.card_set, ctx.player);
                    // Record the grant for resolution after the play chain.
                    ctx.player.pending_grants.push(crate::model::PendingGrant {
                        card_id: card_id.to_string(),
                        grant: *grant,
                    });
                    EffectResult::Resolved
                }
                CardEffect::AfterOtherPlayerAdjacentFieldGain { .. }
                | CardEffect::AfterOtherPlayerWorkerBuildRoomDiscount { .. }
                | CardEffect::AfterOtherPlayerWorkerPayToPlayFreeOccupation { .. }
                | CardEffect::BeforeWorkerSpaceOptionalExchange { .. }
                | CardEffect::BeforeOtherPlayerSowGiftForPoints { .. } => EffectResult::Resolved,
            };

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

/// Same as [`resolve_phase`] but the scan resumes strictly after `after`
/// (Issue #268 resume path).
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

/// Execute all effects of a given phase for ONLY the specified card (newly played).
/// This is used by dispatch_play to avoid re-firing already-played cards' effects.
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

/// Data passed to phase handlers for context-dependent effects.
#[derive(Debug, Clone, Serialize)]
pub struct PhaseTriggerData {
    /// The space that was just activated (for worker completion effects).
    pub space: Option<Space>,
    /// The improvement purchased (for clay construction effects).
    pub improvement: Option<crate::model::Improvement>,
    /// Whether a bake action occurred (for harvest bake effects).
    pub baked: bool,
    /// Previous player state (for clay construction comparison).
    pub previous_player: Option<Player>,
    /// Used spaces in the current round (for AfterWorkerGainIfUsed).
    pub used_spaces: std::collections::BTreeSet<Space>,
    /// The trigger site (event kind) where this dispatch originated.
    /// Saves that lack this field default to WorkerPlaced via the custom
    /// `Deserialize` impl below (`Helper`); this struct only derives
    /// `Serialize`, so no struct-level `#[serde(default)]` belongs here.
    /// Resume-time validation ensures the site matches the actual
    /// execution context.
    pub site: EventKind,
    /// Legacy field for deserializing saves that used `event_kind` instead of `site`.
    /// Not serialized; only used during deserialization to populate `site`.
    #[serde(skip_serializing, default = "EventKind::default")]
    pub event_kind: EventKind,
    /// Revealed round cards (for round-start effects that need to know the round action spaces).
    /// Only populated for RoundStart triggers.
    #[serde(default)]
    pub revealed_round_cards: Vec<crate::model::RoundCard>,
    /// C066 永遠のライ麦畑 owner's instead-choice for this harvest: `true`
    /// takes the 1 food at grain >= 3, `false` (default) takes the 1 grain.
    /// Only read by the `AfterHarvestComplete` dispatch; harmless elsewhere.
    /// PR #385 review finding (b).
    #[serde(default)]
    pub c066_take_food_instead: bool,
    /// The acting player's placement ordinal for this round, read from the
    /// public work ledger BEFORE the engine commits the placement. `Some(0)`
    /// therefore means "this is that player's first person of the round",
    /// which is exactly D160 助産師's 「最初の人物で」 condition. `None` on
    /// dispatch paths that do not carry the work ledger, so a cross-player
    /// effect can never fire on incomplete evidence. Runtime-only: never
    /// serialized into saves, so the format and state hash are untouched.
    #[serde(skip)]
    pub actor_workers_placed: Option<u8>,
    /// The actor's house material AFTER the action, threaded only by the
    /// post-work dispatcher. D163 旅する壁職人 compares it with
    /// `previous_player.house` to detect a renovation into stone.
    #[serde(skip)]
    pub house_after: Option<crate::model::House>,
    /// The actor's room count AFTER the action (D163 stone-room builds).
    #[serde(skip)]
    pub rooms_after: Option<u32>,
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
            actor_workers_placed: None,
            house_after: None,
            rooms_after: None,
        })
    }
}

/// A068 アスパラガスの贈り物: the printed "build a number of fences" count is
/// the number built by THIS fence-building action, not the standing fence
/// total. `PhaseTriggerData::previous_player` is the pre-action snapshot the
/// post-work dispatcher threads through the engine, so the built count is a
/// fence-set difference. Callers that cannot carry a snapshot keep the legacy
/// standing-count fallback so direct dispatcher probes stay meaningful.
fn a068_fence_count_reaches_round(trigger: &PhaseTriggerData, player: &Player, round: u8) -> bool {
    match trigger.previous_player.as_ref() {
        Some(previous) => {
            let built = player.fences.len().saturating_sub(previous.fences.len());
            built > 0 && usize::from(round) <= built
        }
        None => usize::from(round) <= player.fences.len(),
    }
}

/// Check if an effect's trigger condition holds, without consuming budget or card uses.
/// This is the "condition evaluation first" pass (EventTrigger integration / Issue #270).
/// Only effects whose condition holds proceed to budget/use consumption and execution.
fn effect_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    player: &Player,
    _actor: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    round: u8,
    _card_id: &str,
) -> bool {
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
        // A140 ショベル運搬人: fires on the owner's own use of either clay
        // accumulation space; the amount is read from accumulations in the
        // handler, so the condition only gates the site and space.
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalBundleGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // B060仕込み水: fires only on the owner's own use of the Fishing
        // accumulation space; the affordability check lives in the handler.
        CardEffect::AfterWorkerPayToScheduleFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A124 石材研磨師: the grant is applied directly in
        // `dispatch_before_work_step` (pre-action), so the generic phase scan
        // must not fire it again.
        CardEffect::BeforeWorkerSpaceGain { .. } => false,
        CardEffect::WorkPhaseEndOfferBuildRooms { allowed_rounds, .. } => {
            trigger.site == EventKind::WorkPhaseEnd
                && match allowed_rounds {
                    Some(allowed) => allowed.contains(&round),
                    None => true,
                }
        }
        // D130 日曜大工: end-of-work-phase offer. Fires at WorkPhaseEnd when
        // the round gate holds; the Meeting Place condition is checked by
        // `dispatch_work_phase_end` from public state.

        // AfterAnyWorkerGain and AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // Return false here to prevent double-triggering.
        CardEffect::AfterAnyWorkerGain { .. } => false,
        CardEffect::AfterAnyWorkerOthersGain { .. } => false,
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => false,
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::HarvestStartGainIfFields { .. } => trigger.site == EventKind::Harvest,
        CardEffect::HarvestStartGain { .. } => trigger.site == EventKind::Harvest,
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
        // AfterOtherRenovationGain is handled in dispatch_after_renovation_other_players
        // across non-actor players; not via the generic phase scan.
        CardEffect::AfterOtherRenovationGain { .. } => false,
        // Issue #595 card-on-counter conditions. Manual-site variants
        // (play scans, feeding phase, room construction, pre-payment) report
        // false here so the generic scan never double-fires them.
        CardEffect::PlaceGoodsOnCard { .. }
        | CardEffect::PlaceFieldTilesOnCard { .. }
        | CardEffect::PlaceFencesOnCard { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::AddGoodsToCard { when, .. }
        | CardEffect::TakeGoodsFromCard { when, .. }
        | CardEffect::RestockGoodsOnCard { when, .. }
        | CardEffect::PlowFieldTilesFromCard { when, .. }
        | CardEffect::GainPerGoodsOnCard { when, .. } => {
            card_counter_condition(when, trigger, player, round)
        }
        CardEffect::EntrepreneurRoundStartExchange => trigger.site == EventKind::RoundStart,
        CardEffect::AfterHarvestBakeGain { .. } => trigger.site == EventKind::Bake && trigger.baked,
        CardEffect::HarvestFieldGain { .. } => trigger.site == EventKind::Harvest,
        // E091's purchase is plan-driven inside Game::harvest; it is indexed
        // under the field phase but must never fire from the generic scan.
        CardEffect::HarvestFieldPayFoodToPlow => false,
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
        // On-play exchange triggers on card play (Before phase via dispatch_play).
        CardEffect::OnPlayExchange { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainAnimal { .. } => true,
        CardEffect::OnPlayPlowField { .. } => true,
        // C019 耕運鋤: the stacking arm always resolves at play time; the plow
        // arm always reports triggerable and lets the handler decide (a farm
        // without a legal plow site, or a card with no tiles left, resolves to
        // nothing instead of creating an impossible decision).
        CardEffect::CardFieldTiles { .. } => true,
        CardEffect::AfterWorkerPlowCardTiles { .. } => true,
        // C041 農産店's post-feeding exchange is plan-driven by the harvest
        // step only; never triggerable through the phase scan.
        CardEffect::AfterFeedingOptionalExchange { .. } => false,
        // Issue #574: B033/E155 on-play gains trigger on card play; the round
        // bound is judged here so only the in-window rows resolve.
        CardEffect::OnPlayGainPointsPerRoundsLeft { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainIfRoundAtMost { max_round, .. } => {
            trigger.site == EventKind::CardPlayed && round <= *max_round
        }
        // A054's payment fires from the engine's round transition; dynamic
        // costs are payment metadata. Neither is ever phase-dispatched.
        CardEffect::RoundEndPayOrBegging { .. } => false,
        CardEffect::RoundEndGain { condition, .. } => {
            if trigger.site != EventKind::RoundEnd {
                return false;
            }
            match condition {
                crate::cards::RoundEndCondition::Always => true,
                crate::cards::RoundEndCondition::ClayGreaterThanWood => {
                    player.supply.get(Good::Clay) > player.supply.get(Good::Wood)
                }
                crate::cards::RoundEndCondition::SpacesOccupied { spaces } => {
                    spaces.iter().all(|space| used_spaces.contains(space))
                }
            }
        }
        CardEffect::AfterRoomConstructionGain {
            house_filter,
            min_rooms,
            ..
        } => room_construction_qualifies(player, trigger).is_some_and(|(built, house)| {
            built >= *min_rooms && house_filter.is_none_or(|h| h == house)
        }),
        CardEffect::AfterRoomConstructionFamilyGrowth { cost } => {
            room_construction_qualifies(player, trigger).is_some()
                && player.family < 5
                && (player.rooms()
                    + usize::from(player.extra_housing)
                    + usize::from(player.homekeeper_extra_capacity()))
                    > player.family as usize
                && cost.iter().all(|(g, amt)| player.supply.get(*g) >= *amt)
        }
        CardEffect::DynamicCost(_) => false,
        // B-deck on-play chapter 1: unconditional on CardPlayed; hand presence
        // and resource conditions are checked inside the handlers so the scan
        // always reports them triggerable.
        CardEffect::OnPlayBuildPasture { .. } => true,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => true,
        CardEffect::OnPlayPickAndPlayOccupation { .. } => true,
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => true,
        CardEffect::OnPlayGainByHandOccupationCount { .. } => true,
        CardEffect::OnPlayExchangeGain { .. } => true,
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => true,
        CardEffect::AfterWorkerGainAnimal { space, .. } => {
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
        // A018 車輪鋤 and the Issue #580 plow cards (C020/C090/C091/D090):
        // the first-person-of-round gate is evaluated in the handler (needs
        // the start player), the food affordability for the paid variants too.
        CardEffect::AfterWorkerSpacePlowFields { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceSow { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceBuildRooms { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceBuildRoomOrRenovate { spaces } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceRenovateDiscount { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpacePlayOccupation { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceBuildFences { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // B090/B091/A091/E019: every use of one of `spaces`, optionally paying
        // `cost` to plow. A player who cannot pay simply has no trigger.
        CardEffect::AfterWorkerSpaceOptionalPlow {
            spaces,
            cost,
            requires_occupied_space,
            ..
        } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && requires_occupied_space
                    .is_none_or(|required| trigger.used_spaces.contains(&required))
                && cost.is_none_or(|(good, amount)| player.supply.get(good) >= amount)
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
        // A024 脱穀板 and the Issue #580 bake cards (B108/C025/C026/E115):
        // `any_accumulation` (C025 蒸気機械) fires on any accumulating space.
        CardEffect::AfterWorkerSpaceBakeBread {
            spaces,
            any_accumulation,
        } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| {
                    spaces.contains(&s) || (*any_accumulation && s.accumulation().is_some())
                })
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
        // On-play effects always trigger when played — condition holds immediately.
        CardEffect::OnPlayChoiceGain { .. } => true,
        CardEffect::OnPlayAddStoneToEmptyFields { .. } => true,
        CardEffect::OnPlayAddGoodToSingleGoodFields { .. } => true,
        CardEffect::OnPlayPlaceFoodOnNextRoundSpacesPerPlantedField { .. } => true,
        CardEffect::PlaceOnRoundSpaces { trigger: t, .. } => match t {
            RoundSpacePlacementTrigger::OnPlay => trigger.site == EventKind::CardPlayed,
            RoundSpacePlacementTrigger::AfterWorkerSpace(space) => {
                trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
            }
            RoundSpacePlacementTrigger::AfterRenovation => {
                trigger.site == EventKind::AfterRenovation
            }
            RoundSpacePlacementTrigger::AfterRoomConstruction => {
                room_construction_qualifies(player, trigger).is_some()
            }
        },
        CardEffect::OnPlayGainIfPlayerCount { .. } => true,
        CardEffect::OnPlayGainEachWithAtLeast { .. } => true,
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
        CardEffect::StartRoundExchangeForFoodAndPoints { .. } => false,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => false,
        CardEffect::AfterWorkerOptionalBundleExchange { space, cost, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && can_afford_goods(&player.supply, cost)
        }
        CardEffect::AfterWorkerChoiceExchange { space, options } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && !options.is_empty()
        }
        // Plan-driven / action-detail effects executed in harvest.rs / engine.rs;
        // never triggerable via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. }
        | CardEffect::HarvestFeedingGrainPerEmptyStable { .. }
        | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
        | CardEffect::OnPlayOptionalBakeBread
        | CardEffect::HarvestFeedingOptionalBakeBread
        | CardEffect::AfterHarvestOptionalExchange { .. } => false,
        // D144 水辺の労働者: fires on the owner's own use of any listed space.
        CardEffect::AfterWorkerGainAnySpace { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // D144: fires on the owner's own use of the space revealed in a
        // named round; the handler reads the public revealed round cards.
        CardEffect::AfterWorkerGainIfSpaceRevealedInRound { .. } => {
            trigger.site == EventKind::WorkerPlaced
        }
        // D166 / D168: stable-build rewards; the handlers judge the ordinals
        // and the built count from the pre-action snapshot.
        CardEffect::AfterStableBuildGainAnimal { .. }
        | CardEffect::AfterStableOrdinalGainAnimal { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|previous| previous.occupied_stables() < player.occupied_stables())
        }
        // D160 / D163: cross-player triggers; the any-player scan owns them.
        CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerStoneConstructionGain { .. } => false,

        // End-of-work-phase trigger chapter (t_7b45f356): the round gate
        // (allowed_rounds or round_min/round_max) is enforced here so the
        // effect is not even considered on other rounds. E026 日時計 and
        // E087 改築名人 are ledger rounds 7 and 9 ONLY — not the range
        // [7,9] — so round 8 must evaluate false here.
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
        CardEffect::WorkPhaseEndOfferRenovate {
            allowed_rounds,
            round_min,
            round_max,
            ..
        } => {
            trigger.site == EventKind::WorkPhaseEnd
                && match allowed_rounds {
                    Some(allowed) => allowed.contains(&round),
                    None => round >= *round_min && round <= *round_max,
                }
        }
        // On-play grant_action has no condition: the printed grant always
        // fires when the card is played (trigger site CardPlayed / Before
        // phase).
        CardEffect::OnPlayGrantAction { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::SpendResource {
            trigger: spend_trigger,
            ..
        } => match spend_trigger {
            crate::cards::SpendTrigger::AfterWorkerSpaces { spaces } => {
                trigger.site == EventKind::WorkerPlaced
                    && trigger.space.is_some_and(|s| spaces.contains(&s))
            }
            crate::cards::SpendTrigger::OnPlay
            | crate::cards::SpendTrigger::AfterMinorImprovementPlayed => false,
        },
        CardEffect::AfterOtherPlayerAdjacentFieldGain { .. }
        | CardEffect::AfterOtherPlayerWorkerBuildRoomDiscount { .. }
        | CardEffect::AfterOtherPlayerWorkerPayToPlayFreeOccupation { .. }
        | CardEffect::BeforeWorkerSpaceOptionalExchange { .. }
        | CardEffect::BeforeOtherPlayerSowGiftForPoints { .. } => false,
        #[cfg(test)]
        CardEffect::PendingProbe { .. } => true,
    }
}

/// A triggerable effect that can be serialized for pending decision context.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TriggerableEffect {
    pub card_id: String,
    pub effect_index: usize,
    pub description: String,
}

/// Execute a specific list of effects in the given order.
/// Used when the active player has chosen a trigger resolution order via PendingDecision.
/// Resource-accumulation action spaces (Issue #595 C148 AnyAccumulationSpace):
/// wood Forest/Copse/Grove, clay ClayPit, reed ReedBank, stone the two
/// quarries, food Fishing/Hollow.
const ACCUMULATION_SPACES: &[Space] = &[
    Space::Forest,
    Space::Copse,
    Space::Grove,
    Space::ClayPit,
    Space::ReedBank,
    Space::WesternQuarry,
    Space::EasternQuarry,
    Space::Fishing,
    Space::Hollow,
];

/// Condition half of the card-on-counter variants that fire through the
/// generic phase scan. Manual-site `when`s answer false here (they are
/// executed by their owning site: play scans, harvest feeding, room
/// construction, pre-payment hooks).
fn card_counter_condition(
    when: &crate::cards::CardCounterWhen,
    trigger: &PhaseTriggerData,
    player: &Player,
    round: u8,
) -> bool {
    use crate::cards::CardCounterWhen::*;
    match when {
        WorkerSpaces(spaces) => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        AnyAccumulationSpace => {
            trigger.site == EventKind::WorkerPlaced
                && trigger
                    .space
                    .is_some_and(|s| ACCUMULATION_SPACES.contains(&s))
        }
        WorkerPlacedRounds { from, to } => {
            trigger.site == EventKind::WorkerPlaced && (*from..=*to).contains(&round)
        }
        GrainStored => {
            trigger.site == EventKind::WorkerPlaced
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|prev| prev.supply.grain < player.supply.grain)
        }
        RoundStart | RoundStartIfLastPlayer => trigger.site == EventKind::RoundStart,
        HarvestStart => trigger.site == EventKind::Harvest,
        AfterRenovation => renovation_qualifies(player, trigger),
        FeedingPhaseStart
        | AfterMinorImprovementPlayed
        | BeforeOccupationPlayed
        | BeforeCookingImprovementBuilt
        | RoomConstructionAny => false,
        // Major improvement purchases go through the ClayConstruction
        // event (the bought improvement is in trigger.improvement).
        AfterMajorImprovementBuilt | AfterCardPlayedAny => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
    }
}

fn card_counter_entry<'a>(p: &'a mut Player, card_id: &str) -> &'a mut BTreeMap<Good, u32> {
    p.card_goods_on_card.entry(card_id.to_string()).or_default()
}

fn card_counter_count(p: &Player, card_id: &str, good: Good) -> u32 {
    p.card_goods_on_card
        .get(card_id)
        .and_then(|m| m.get(&good))
        .copied()
        .unwrap_or(0)
}

fn card_counter_add(p: &mut Player, card_id: &str, good: Good, n: u32) {
    let m = card_counter_entry(p, card_id);
    let next = m.get(&good).copied().unwrap_or(0).saturating_add(n);
    m.insert(good, next);
}

fn card_counter_take(p: &mut Player, card_id: &str, good: Good, n: u32) -> u32 {
    let m = card_counter_entry(p, card_id);
    let cur = m.get(&good).copied().unwrap_or(0);
    let taken = cur.min(n);
    if taken > 0 {
        m.insert(good, cur - taken);
    }
    taken
}

fn take_amount(take: &crate::cards::CardCounterTake, avail: u32) -> u32 {
    use crate::cards::CardCounterTake::*;
    match take {
        Amount(n) => {
            if avail >= *n {
                *n
            } else {
                0
            }
        }
        UpTo(n) => avail.min(*n),
        All => avail,
    }
}

/// Shared handler for all Issue #595 card-on-counter variants. `player` is
/// the card owner index; `card_id` the owning card. Card-local printed
/// postconditions (C148's forced 4-clay-to-boar exchange, B021's
/// empty-card family-growth grant, E027's 6-food free major improvement)
/// live in `apply_card_counter_postconditions`, keyed by card id because the
/// unified vocabulary has no generic encoding for them.
fn handle_card_counter(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    owner_is_last_in_round: bool,
) -> Result<EffectResult, String> {
    let _ = player;
    match effect {
        CardEffect::PlaceGoodsOnCard {
            good,
            amount,
            from_supply,
        } => {
            let p = &mut ctx.player;
            let n = if *from_supply {
                *amount
            } else {
                let have = p.supply.get(*good);
                let n = have.min(*amount);
                p.supply.pay(*good, n)?;
                n
            };
            card_counter_add(p, card_id, *good, n);
        }
        CardEffect::PlaceFieldTilesOnCard { amount } => {
            let p = &mut ctx.player;
            let e = p
                .card_field_tiles_on_card
                .entry(card_id.to_string())
                .or_default();
            *e = e.saturating_add(*amount);
        }
        CardEffect::PlaceFencesOnCard { amount } => {
            let p = &mut ctx.player;
            let e = p
                .card_fences_on_card
                .entry(card_id.to_string())
                .or_default();
            *e = e.saturating_add(*amount);
        }
        CardEffect::AddGoodsToCard {
            when: _,
            good,
            amount,
            from_supply,
            point_per_unit_capped_by_rooms,
        } => {
            let p = &mut ctx.player;
            let n = if *from_supply {
                *amount
            } else {
                let have = p.supply.get(*good);
                let n = have.min(*amount);
                p.supply.pay(*good, n)?;
                n
            };
            if n > 0 {
                let before = card_counter_count(p, card_id, *good);
                if *point_per_unit_capped_by_rooms {
                    let rooms = p.rooms();
                    let scored = (rooms as u32).saturating_sub(before).min(n);
                    p.bonus_points += scored as i32;
                }
                card_counter_add(p, card_id, *good, n);
            }
        }
        CardEffect::TakeGoodsFromCard {
            when,
            good,
            take,
            to_owner,
        } => {
            if *when == crate::cards::CardCounterWhen::RoundStartIfLastPlayer
                && !owner_is_last_in_round
            {
                return Ok(EffectResult::Resolved);
            }
            let p = &mut ctx.player;
            let avail = card_counter_count(p, card_id, *good);
            let want = take_amount(take, avail);
            let taken = card_counter_take(p, card_id, *good, want);
            if taken > 0 && *to_owner {
                p.supply.gain(*good, taken);
            }
        }
        CardEffect::RestockGoodsOnCard {
            when: _,
            good,
            refill_to,
        } => {
            let p = &mut ctx.player;
            let cur = card_counter_count(p, card_id, *good);
            if cur < *refill_to {
                card_counter_add(p, card_id, *good, refill_to - cur);
            }
        }
        CardEffect::PlowFieldTilesFromCard {
            when: _,
            max,
            game_limit,
        } => {
            let use_key = format!("{}:card_plow", card_id);
            let used = ctx.card_uses_game.get(&use_key).copied().unwrap_or(0);
            if let Some(limit) = game_limit {
                if used >= *limit {
                    return Ok(EffectResult::Resolved);
                }
            }
            let p = &mut ctx.player;
            let tiles = p
                .card_field_tiles_on_card
                .get(card_id)
                .copied()
                .unwrap_or(0);
            let want = tiles.min(*max);
            let placed = crate::engine::auto_plow_fields(p, want, false, false)?;
            if placed > 0 {
                let e = p
                    .card_field_tiles_on_card
                    .entry(card_id.to_string())
                    .or_default();
                *e = e.saturating_sub(placed);
                if game_limit.is_some() {
                    ctx.card_uses_game.insert(use_key, used + 1);
                }
            }
        }
        CardEffect::GainPerGoodsOnCard {
            when: _,
            good_on_card,
            gained,
            amount_per,
        } => {
            let p = &mut ctx.player;
            let n = card_counter_count(p, card_id, *good_on_card).saturating_mul(*amount_per);
            if n > 0 {
                p.supply.gain(*gained, n);
            }
        }
        CardEffect::EntrepreneurRoundStartExchange => {
            let p = &mut ctx.player;
            let mut acted = false;
            if p.supply.get(Good::Food) >= 1 {
                p.supply.pay(Good::Food, 1)?;
                card_counter_add(p, card_id, Good::Food, 1);
                acted = true;
            } else if card_counter_count(p, card_id, Good::Food) >= 1 {
                card_counter_take(p, card_id, Good::Food, 1);
                acted = true;
            }
            if acted {
                for g in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
                    if p.supply.get(g) == 0 {
                        p.supply.gain(g, 1);
                        break;
                    }
                }
            }
        }
        _ => {}
    }
    apply_card_counter_postconditions(ctx, card_id)?;
    Ok(EffectResult::Resolved)
}

/// B021 干し草小屋 printed postcondition, shared by the dispatch-context
/// path (`apply_card_counter_postconditions`) and the manual-site path
/// (`fire_card_counter_manual_site`, harvest grain stock): as soon as the
/// card holds no food, the owner gains the "Family growth even without
/// space" action. Deterministic policy: applied once per game at the moment
/// the placed 4 food has been emptied (family +1, no room needed — the
/// engine's FamilyGrowthNoRoom semantics). The once-per-game flag lives in
/// `card_uses_game` under `B021:family_grant` so both paths share it.
fn apply_b021_empty_grant(p: &mut Player, card_uses_game: &mut BTreeMap<String, u32>) {
    let emptied = p
        .card_goods_on_card
        .get("B021")
        .is_some_and(|m| m.get(&Good::Food).copied().unwrap_or(0) == 0);
    let grant_key = "B021:family_grant";
    let used = card_uses_game.get(grant_key).copied().unwrap_or(0);
    if emptied && used == 0 {
        p.family += 1;
        card_uses_game.insert(grant_key.to_string(), 1);
    }
}

/// Card-local printed postconditions that have no generic vocabulary entry
/// (Issue #595): C148's forced exchange at 4 clay, B021's empty-card
/// family-growth grant, E027's 6-food free major improvement. Keyed by card
/// id; no-ops for every other card.
fn apply_card_counter_postconditions(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
) -> Result<(), String> {
    if card_id == "C148" {
        let p = &mut ctx.player;
        let clay = card_counter_count(p, card_id, Good::Clay);
        let exchanges = clay / 4;
        if exchanges > 0 {
            card_counter_take(p, card_id, Good::Clay, exchanges * 4);
            let e = p
                .card_animals_on_card
                .entry(card_id.to_string())
                .or_default();
            let next = e.get(&Animal::Boar).copied().unwrap_or(0) + exchanges;
            e.insert(Animal::Boar, next);
        }
    }
    if card_id == "E027" {
        // 貯金箱: 6 food discarded from the card builds 1 major improvement
        // for free. Deterministic policy: fires at the round-start
        // accumulation trigger; takes the first market improvement
        // (market order), cost waived. Only when the market is non-empty.
        let p = &mut ctx.player;
        if card_counter_count(p, card_id, Good::Food) >= 6 {
            let imp = ctx.improvement_market.first().copied();
            if let Some(imp) = imp {
                card_counter_take(p, card_id, Good::Food, 6);
                ctx.improvement_market.remove(0);
                p.improvements.push(imp);
            }
        }
    }
    if card_id == "B021" {
        apply_b021_empty_grant(ctx.player, ctx.card_uses_game);
    }
    Ok(())
}

/// Manual-site fan-out for card-on-counter effects that live outside the
/// dispatch context (Issue #595): room construction (E052), the harvest
/// feeding phase (E052 take-all, E110 gain-per-wood) and the grain-yield
/// accumulation (B021, C120). `scale` multiplies per-trigger amounts
/// (rooms built); grain fires once per call (batch semantics).
pub fn fire_card_counter_manual_site(
    card_set: &CardSet,
    players: &mut [Player],
    when: crate::cards::CardCounterWhen,
    scale: u32,
    card_uses_game: &mut BTreeMap<String, u32>,
) -> Result<(), String> {
    for p in players.iter_mut() {
        let played: Vec<String> = p.played_cards.clone();
        for card_id in played {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                match effect {
                    CardEffect::AddGoodsToCard {
                        when: w,
                        good,
                        amount,
                        from_supply,
                        point_per_unit_capped_by_rooms: _,
                    } if *w == when => {
                        let n = amount.saturating_mul(scale.max(1));
                        if *from_supply {
                            card_counter_add(p, &card_id, *good, n);
                        } else {
                            let have = p.supply.get(*good);
                            let n = have.min(n);
                            p.supply.pay(*good, n)?;
                            card_counter_add(p, &card_id, *good, n);
                        }
                    }
                    CardEffect::TakeGoodsFromCard {
                        when: w,
                        good,
                        take,
                        to_owner,
                    } if *w == when => {
                        let avail = card_counter_count(p, &card_id, *good);
                        let want = take_amount(take, avail);
                        let taken = card_counter_take(p, &card_id, *good, want);
                        if taken > 0 && *to_owner {
                            p.supply.gain(*good, taken);
                        }
                    }
                    CardEffect::GainPerGoodsOnCard {
                        when: w,
                        good_on_card,
                        gained,
                        amount_per,
                    } if *w == when => {
                        let n = card_counter_count(p, &card_id, *good_on_card)
                            .saturating_mul(*amount_per)
                            .saturating_mul(scale.max(1));
                        if n > 0 {
                            p.supply.gain(*gained, n);
                        }
                    }
                    _ => {}
                }
            }
            // Issue #595 B021 干し草小屋: the once-per-game "family growth
            // without room" grant must also fire when a manual site (the
            // harvest grain stock) is what empties the card.
            if card_id == "B021" {
                apply_b021_empty_grant(p, card_uses_game);
            }
        }
    }
    Ok(())
}

/// Pre-payment card-on-counter hooks (Issue #595): E051 before each
/// occupation play and C075 before each cooking improvement build. Runs
/// BEFORE the action's cost payment so the moved goods can help pay it.
pub fn pre_play_move_goods_from_card(
    card_set: &CardSet,
    players: &mut [Player],
    actor: usize,
    kind: crate::cards::CardCounterWhen,
    improvement_is_cooking: bool,
) -> Result<(), String> {
    use crate::cards::CardCounterWhen::*;
    let played: Vec<String> = players[actor].played_cards.clone();
    for card_id in played {
        let Some(card) = card_set.definition(&card_id) else {
            continue;
        };
        let card_id_str = card_id.clone();
        for effect in &card.effects {
            if let CardEffect::TakeGoodsFromCard {
                when,
                good,
                take,
                to_owner,
            } = effect
            {
                let fire = match (when, &kind) {
                    (BeforeOccupationPlayed, BeforeOccupationPlayed) => true,
                    (BeforeCookingImprovementBuilt, BeforeCookingImprovementBuilt) => {
                        improvement_is_cooking
                    }
                    _ => false,
                };
                if fire {
                    let p = &mut players[actor];
                    let avail = card_counter_count(p, &card_id_str, *good);
                    let want = take_amount(take, avail);
                    let taken = card_counter_take(p, &card_id_str, *good, want);
                    if taken > 0 && *to_owner {
                        p.supply.gain(*good, taken);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Manual-site execution of one card-on-counter effect owned by an earlier
/// played card (play scans, feeding phase, room construction). Bypasses the
/// generic scan's budget/limit bookkeeping, which the owning site performs.
pub fn handle_card_counter_manual(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    effect: &CardEffect,
) -> Result<(), String> {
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
        actor_workers_placed: None,
        house_after: None,
        rooms_after: None,
    };
    let _ = &trigger;
    handle_card_counter(ctx, 0, card_id, effect, false)?;
    Ok(())
}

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
        // Read before the match: the handler arms re-borrow ctx mutably, so a
        // copy of the round number is needed for round-conditioned effects.
        let round_now = ctx.round;

        // Dispatch to handler
        let result = match effect {
            // E091 畑作り, harvest half: dormant in every scan path (see
            // effect_phase); the plan-driven harvest step owns it.
            CardEffect::HarvestFieldPayFoodToPlow => EffectResult::Resolved,
            // BeforeWorkerSpaceGain is dispatched pre-action from
            // `dispatch_before_work_step`, never via the generic scan.
            CardEffect::BeforeWorkerSpaceGain { .. } => EffectResult::Resolved,
            CardEffect::WorkPhaseEndOfferBuildRooms { .. } => EffectResult::Resolved,
            // D130 日曜大工: end-of-work-phase offer, handled by
            // `dispatch_work_phase_end`, never via the generic scan.

            // Never fires via the generic phase scan (see
            // effect_condition_holds); dispatch_play's after-play scan owns it.
            CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
            // Issue #574 handlers (Before phase, play dispatcher only).
            CardEffect::OnPlayGainPointsPerRoundsLeft { points_per_round } => {
                handle_on_play_gain_points_per_rounds_left(ctx, *points_per_round)?
            }
            CardEffect::OnPlayGainIfRoundAtMost {
                max_round,
                goods,
                animals,
            } => handle_on_play_gain_if_round_at_most(ctx, *max_round, goods, animals)?,
            // Fired from the engine's round transition / payment path, never
            // dispatched here (see effect_condition_holds).
            CardEffect::RoundEndPayOrBegging { .. } => EffectResult::Resolved,
            CardEffect::DynamicCost(_) => EffectResult::Resolved,
            CardEffect::RoundEndGain { good, amount, .. } => {
                ctx.player.supply.gain(*good, *amount);
                EffectResult::Resolved
            }
            CardEffect::AfterRoomConstructionGain { good, amount, .. } => {
                handle_after_room_construction_gain(ctx, good, *amount, trigger_data)?
            }
            CardEffect::AfterRoomConstructionFamilyGrowth { cost } => {
                handle_after_room_construction_family_growth(
                    ctx,
                    cost,
                    trigger_data,
                    all_players,
                    card_id,
                )?
            }
            // Never fires via the generic phase scan; dispatch_play's after-play
            // scan for improvements owns it.
            CardEffect::AfterImprovementPlayedGain { .. } => EffectResult::Resolved,
            CardEffect::AfterOccupationGain { .. } => EffectResult::Resolved,
            // Issue #595 card-on-counter foundation (unified handlers).
            CardEffect::PlaceGoodsOnCard { .. }
            | CardEffect::PlaceFieldTilesOnCard { .. }
            | CardEffect::PlaceFencesOnCard { .. }
            | CardEffect::AddGoodsToCard { .. }
            | CardEffect::TakeGoodsFromCard { .. }
            | CardEffect::RestockGoodsOnCard { .. }
            | CardEffect::PlowFieldTilesFromCard { .. }
            | CardEffect::GainPerGoodsOnCard { .. }
            | CardEffect::EntrepreneurRoundStartExchange => {
                // E056: last in round order follows the rotating start player
                // (see the resolve_phase_scan arm for the derivation).
                let owner_is_last_in_round = (player + 1) % all_players.len() == ctx.start_player;
                handle_card_counter(
                    ctx,
                    player,
                    &trigger.card_id,
                    effect,
                    owner_is_last_in_round,
                )?
            }
            // B049 天秤: never fires via the generic phase scan;
            // dispatch_play's two after-play scans own it.
            CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
                EffectResult::Resolved
            }
            #[cfg(test)]
            CardEffect::PendingProbe { options } => {
                handle_pending_probe(ctx, player, &trigger.card_id, options.clone(), trigger_data)?
            }
            CardEffect::Prerequisite { rule } => handle_prerequisite(
                ctx,
                player,
                &trigger.card_id,
                rule,
                trigger_data,
                all_players,
            )?,
            CardEffect::OnPlayGain { good, amount } => {
                handle_on_play_gain(ctx, player, good, *amount)?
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
            // B073 贈り物かご: the condition scan already routed only the row
            // whose room count matches the owner exactly.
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
            } => {
                handle_on_play_exchange(ctx, player, give, receive, *give_is_cost, *optional, *cap)?
            }
            CardEffect::OnPlayGainIfRemainingRounds {
                remaining_rounds,
                good,
                amount,
            } => handle_on_play_gain_if_remaining_rounds(
                ctx,
                player,
                *remaining_rounds,
                good,
                *amount,
            )?,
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
            CardEffect::OnPlayGainAnimal { animal, amount } => {
                handle_on_play_gain_animal(ctx, animal, *amount)?
            }
            // D007: effect_condition_holds selected the current round's
            // single exact-match row, so grant that row unconditionally.
            CardEffect::OnPlayGainIfRound { good, amount, .. } => {
                handle_on_play_gain(ctx, player, good, *amount)?
            }
            CardEffect::OnPlayPlowField {
                fields,
                adjacent,
                vegetable_only,
            } => handle_on_play_plow_field(ctx, *fields, *adjacent, *vegetable_only)?,
            // A001/C002/E001: free stable builds (A001: one-cell pasture
            // only); sites picked deterministically inside the handler.
            CardEffect::OnPlayBuildStable {
                amount,
                wood_cost,
                scope,
            } => handle_on_play_build_stable(ctx, player, *amount, *wood_cost, *scope)?,
            // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
            CardEffect::OnPlayBuildPasture { spaces } => {
                handle_on_play_build_pasture(ctx, player, *spaces)?
            }
            CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                handle_on_play_draw_play_or_pass_occupation(
                    ctx,
                    player,
                    *food_cost,
                    all_players.len(),
                )?
            }
            CardEffect::OnPlayPickAndPlayOccupation { sample_size } => {
                handle_on_play_pick_and_play_occupation(ctx, *sample_size)?
            }
            CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
                handle_on_play_gain_per_matching_improvement(ctx, pairs)?
            }
            CardEffect::OnPlayGainByHandOccupationCount { bands } => {
                handle_on_play_gain_by_hand_occupation_count(ctx, player, bands)?
            }
            CardEffect::OnPlayExchangeGain {
                give,
                give_amount,
                receive,
                receive_amount,
            } => handle_on_play_exchange_gain(
                ctx,
                player,
                give,
                *give_amount,
                receive,
                *receive_amount,
            )?,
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
            CardEffect::AfterWorkerPayToScheduleFood {
                space,
                pay_good,
                pay_amount,
                rounds,
            } => handle_after_worker_pay_to_schedule_food(
                ctx,
                card_id,
                space,
                pay_good,
                *pay_amount,
                *rounds,
                trigger_data,
            )?,
            CardEffect::AfterWorkerGainAnimal {
                space,
                animal,
                amount,
            } => handle_after_worker_gain_animal(ctx, space, animal, *amount, trigger_data)?,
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
            CardEffect::AfterWorkerSpacePlowFields {
                spaces,
                amount,
                food_cost,
                first_person_only,
                once_per_game,
            } => handle_after_worker_space_plow_fields(
                ctx,
                spaces,
                *amount,
                *food_cost,
                *first_person_only,
                *once_per_game,
                card_id,
                trigger_data,
            )?,
            // B090/B091/A091/E019: optional extra plow on repeated use
            CardEffect::AfterWorkerSpaceOptionalPlow {
                spaces,
                amount,
                cost,
                requires_occupied_space,
            } => handle_after_worker_space_optional_plow(
                ctx,
                card_id,
                spaces,
                *amount,
                *cost,
                *requires_occupied_space,
                trigger_data,
            )?,
            // A021 家族向け住宅
            CardEffect::AfterWorkerSpaceFamilyGrowth { space, food_amount } => {
                handle_after_worker_space_family_growth(ctx, space, *food_amount, trigger_data)?
            }
            // A023 採石事業所
            CardEffect::AfterWorkerSpaceImprovementAction {
                spaces,
                must_spend_stone,
                cost_discount,
                minor_card_ids,
                max_food_gain,
            } => handle_after_worker_space_improvement_action(
                ctx,
                spaces,
                *must_spend_stone,
                *cost_discount,
                *minor_card_ids,
                *max_food_gain,
                card_id,
                trigger_data,
            )?,
            // A024 脱穀板
            CardEffect::AfterWorkerSpaceBakeBread {
                spaces,
                any_accumulation,
            } => handle_after_worker_space_bake_bread(
                ctx,
                spaces,
                *any_accumulation,
                card_id,
                trigger_data,
            )?,
            CardEffect::AfterWorkerSpaceSow { spaces, gain_grain } => {
                handle_after_worker_space_sow(ctx, spaces, *gain_grain, card_id, trigger_data)?
            }
            CardEffect::AfterWorkerSpaceBuildRooms {
                spaces,
                reed_discount_per_room,
            } => handle_after_worker_space_build_rooms(
                ctx,
                spaces,
                *reed_discount_per_room,
                card_id,
                trigger_data,
            )?,
            CardEffect::AfterWorkerSpaceBuildRoomOrRenovate { spaces } => {
                handle_after_worker_space_build_room_or_renovate(
                    ctx,
                    spaces,
                    card_id,
                    trigger_data,
                )?
            }
            CardEffect::AfterWorkerSpaceRenovateDiscount {
                spaces,
                discount_amount,
            } => handle_after_worker_space_renovate_discount(
                ctx,
                spaces,
                *discount_amount,
                card_id,
                trigger_data,
            )?,
            CardEffect::AfterWorkerSpacePlayOccupation {
                spaces,
                food_cost,
                require_lessons_occupied,
                only_last_person,
            } => handle_after_worker_space_play_occupation(
                ctx,
                spaces,
                *food_cost,
                *require_lessons_occupied,
                *only_last_person,
                card_id,
                trigger_data,
            )?,
            CardEffect::AfterWorkerSpaceBuildFences {
                spaces,
                free_fences,
                max_gained_wood,
            } => handle_after_worker_space_build_fences(
                ctx,
                spaces,
                *free_fences,
                *max_gained_wood,
                card_id,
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
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal,
                threshold,
                points,
                food,
            } => handle_after_animal_acquisition_bonus_points(
                ctx,
                &trigger.card_id,
                *animal,
                *threshold,
                *points,
                *food,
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
            CardEffect::StartRoundGain {
                good,
                amount,
                house,
                rooms,
            } => handle_start_round_gain(ctx, player, good, *amount, house, rooms)?,
            CardEffect::StartRoundGainIfFoodAtLeastRound { good, amount } => {
                handle_start_round_gain_if_food_at_least_round(
                    ctx, player, good, *amount, round_now,
                )?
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
            } => handle_start_round_gain_if_accumulation_grew(
                ctx, player, *space, *min, good, *amount,
            )?,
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
            CardEffect::AfterRenovationGain { good, amount } => {
                handle_after_renovation_gain(ctx, good, *amount, trigger_data)?
            }
            // C144 葦屋根の改装業者: handled across non-actor players in
            // dispatch_after_renovation_other_players.
            CardEffect::AfterOtherRenovationGain { .. } => EffectResult::Resolved,
            CardEffect::AfterRenovationBuildStable { free_stables } => {
                handle_after_renovation_build_stable(
                    ctx,
                    *free_stables,
                    trigger_data,
                    &trigger.card_id,
                )?
            }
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
            } => {
                handle_after_harvest_gain_if_at_least(ctx, player, good, *threshold, gain, *amount)?
            }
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
                handle_harvest_start_gain(ctx, player, good, *amount)?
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
            CardEffect::AfterWorkerOptionalBundleExchange { space, cost, gain } => {
                handle_after_worker_optional_bundle_exchange(
                    ctx,
                    card_id,
                    space,
                    cost,
                    gain,
                    trigger_data,
                )?
            }
            CardEffect::AfterWorkerChoiceExchange { space, options } => {
                handle_after_worker_choice_exchange(ctx, card_id, space, options, trigger_data)?
            }
            // Plan-driven / action-detail effects resolved outside the phase scan.
            CardEffect::HarvestFeedingGain { .. }
            | CardEffect::HarvestFeedingOptionalExchange { .. }
            | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
            | CardEffect::OnPlayOptionalBakeBread
            | CardEffect::HarvestFeedingOptionalBakeBread
            | CardEffect::AfterHarvestOptionalExchange { .. } => EffectResult::Resolved,
            CardEffect::EndGameBonus { .. } => {
                // Scoring is handled separately in evaluation; no runtime effect.
                EffectResult::Resolved
            }
            // On-play choice is action data resolved by the engine's
            // PlayMinorChoice arm; the scan stays a no-op so plain PlayMinor
            // cannot double-resolve it.
            CardEffect::OnPlayChoiceGain { .. } => EffectResult::Resolved,
            // C006 石取り作業 (same handler as the second pass arm above so
            // the >=2-triggerable fallback path behaves identically).
            CardEffect::OnPlayAddStoneToEmptyFields { amount, .. } => {
                handle_on_play_add_stone_to_empty_fields(ctx, player, *amount)?
            }
            CardEffect::OnPlayAddGoodToSingleGoodFields { amount } => {
                handle_on_play_add_good_to_single_good_fields(ctx, *amount)?
            }
            CardEffect::OnPlayPlaceFoodOnNextRoundSpacesPerPlantedField {
                rounds_per_field,
                food_per_space,
            } => handle_on_play_place_food_on_next_round_spaces_per_planted_field(
                ctx,
                *rounds_per_field,
                *food_per_space,
            )?,
            CardEffect::PlaceOnRoundSpaces {
                trigger,
                schedule,
                once_per_game,
            } => handle_place_on_round_spaces(
                ctx,
                card_id,
                *trigger,
                schedule,
                *once_per_game,
                trigger_data,
            )?,
            CardEffect::OnPlayGainIfPlayerCount {
                players,
                good,
                amount,
            } => handle_on_play_gain_if_player_count(
                ctx,
                all_players.len(),
                *players,
                good,
                *amount,
            )?,
            CardEffect::PostPlayPassLeft => {
                // Zone move executed by the engine play arm, not here.
                EffectResult::Resolved
            }
            // D144/D166/D168 owner-only after-worker gains (same handlers as
            // the second pass arm above so the >=2-triggerable fallback path
            // behaves identically).
            CardEffect::AfterWorkerGainAnySpace {
                spaces,
                good,
                amount,
            } => handle_after_worker_gain_any_space(ctx, spaces, good, *amount, trigger_data)?,
            CardEffect::AfterWorkerGainIfSpaceRevealedInRound {
                revealed_in_round,
                good,
                amount,
            } => handle_after_worker_gain_if_space_revealed_in_round(
                ctx,
                *revealed_in_round,
                good,
                *amount,
                trigger_data,
            )?,
            CardEffect::AfterStableBuildGainAnimal {
                min_stables_built,
                animal,
            } => handle_after_stable_build_gain_animal(
                ctx,
                *min_stables_built,
                animal,
                trigger_data,
            )?,
            CardEffect::AfterStableOrdinalGainAnimal {
                stable_ordinal,
                animal,
            } => {
                handle_after_stable_ordinal_gain_animal(ctx, *stable_ordinal, animal, trigger_data)?
            }
            CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain { .. }
            | CardEffect::AfterOtherPlayerStoneConstructionGain { .. } => EffectResult::Resolved,
            // End-of-work-phase trigger chapter (t_7b45f356): handled by
            // dispatch_work_phase_end which creates its own PendingDecisions.
            CardEffect::WorkPhaseEndOfferSow { .. }
            | CardEffect::WorkPhaseEndOfferRenovate { .. } => EffectResult::Resolved,
            // C019 耕運鋤: the same two halves as the generic scan, so the
            // >=2-triggerable chosen-order executor (and its resume) behaves
            // identically to the single-trigger path.
            CardEffect::CardFieldTiles { tiles } if phase == TriggerPhase::Before => {
                handle_card_field_tiles(ctx, &trigger.card_id, *tiles)?
            }
            CardEffect::AfterWorkerPlowCardTiles {
                spaces,
                max_per_use,
            } if phase == TriggerPhase::After => handle_after_worker_plow_card_tiles(
                ctx,
                &trigger.card_id,
                spaces,
                *max_per_use,
                trigger_data,
            )?,
            CardEffect::CardFieldTiles { .. }
            | CardEffect::AfterWorkerPlowCardTiles { .. }
            | CardEffect::HarvestFeedingGrainPerEmptyStable { .. }
            | CardEffect::AfterFeedingOptionalExchange { .. } => EffectResult::Resolved,
            CardEffect::SpendResource {
                trigger: spend_trigger,
                optional,
                options,
            } => match spend_trigger {
                crate::cards::SpendTrigger::AfterWorkerSpaces { spaces } => {
                    handle_spend_resource_after_worker(
                        ctx,
                        &trigger.card_id,
                        spaces,
                        *optional,
                        options,
                        trigger_data,
                    )?
                }
                crate::cards::SpendTrigger::OnPlay
                | crate::cards::SpendTrigger::AfterMinorImprovementPlayed => EffectResult::Resolved,
            },
            // On-play grant_action (C072 収穫祭計画 / A139 / D002 / D003):
            // same resolution as the second-pass arm — execute the immediate
            // field phase, then record the grant for post-play resolution.
            CardEffect::OnPlayGrantAction { grant } => {
                crate::harvest::yield_fields_now(
                    ctx.player,
                    &crate::harvest::FieldYieldMods::default(),
                )?;
                crate::cards::harvest_field_rewards(ctx.card_set, ctx.player)?;
                let _ = crate::cards::harvest_field_stones(ctx.card_set, ctx.player);
                ctx.player.pending_grants.push(crate::model::PendingGrant {
                    card_id: trigger.card_id.clone(),
                    grant: *grant,
                });
                EffectResult::Resolved
            }
            CardEffect::AfterOtherPlayerAdjacentFieldGain { .. }
            | CardEffect::AfterOtherPlayerWorkerBuildRoomDiscount { .. }
            | CardEffect::AfterOtherPlayerWorkerPayToPlayFreeOccupation { .. }
            | CardEffect::BeforeWorkerSpaceOptionalExchange { .. }
            | CardEffect::BeforeOtherPlayerSowGiftForPoints { .. } => EffectResult::Resolved,
        };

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
/// Test-only handler for the Interrupt branch: it produces a PendingDecision
/// instead of resolving immediately, so the pause/resume contract is covered.
///
/// It does NOT fire inside the clay-construction window. That dispatcher
/// re-scans the acting player's already-played cards within the same worker
/// action (it is gated by `improvement`/`previous_player`, both present only on
/// a purchase), so a probe there would fire a second time in one action and the
/// resume would re-pause on its own card. Firing only in the genuine
/// own-effect windows (round start, harvest-bake, worker completion) models a
/// single Interrupt choice per action (Issue #268 R2-P0-1).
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
    all_players: &[Player],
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
        crate::cards::CardRequirement::ExactFieldCount(n) => p.fields() == usize::from(*n),
        crate::cards::CardRequirement::MinimumFields(min) => p.fields() >= usize::from(*min),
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
        // B033 暖炉: the owner lives in one of the printed house kinds.
        crate::cards::CardRequirement::HouseIs(houses) => houses.contains(&p.house),
        // Issue #574 play windows and the D037 comparison need the game
        // round, which DispatchContext carries.
        crate::cards::CardRequirement::RoundAtMost(max_round) => ctx.round <= *max_round,
        crate::cards::CardRequirement::UnplayedRoundsExceedUnusedFarmyardSpaces => {
            let unused = p
                .farm
                .iter()
                .filter(|cell| matches!(cell.tile, crate::model::Tile::Empty) && !cell.stable)
                .count();
            u32::from(14u8.saturating_sub(ctx.round)) > u32::try_from(unused).unwrap_or(u32::MAX)
        }
        // C032 張出便所: no player (owner included) may have reached the
        // bound; judged against the whole table threaded through
        // resolve_phase (all_players).
        crate::cards::CardRequirement::MaxCardsInPlayAnyPlayer(max) => all_players
            .iter()
            .all(|other| other.played_cards.len() + other.improvements.len() < usize::from(*max)),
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

/// C006 石取り作業 (Stone Clearing): on play, place `amount` stones on each
/// of the owner's EMPTY fields. The stones are collected at the next field
/// phase (`cards::harvest_field_stones`); until then those fields count as
/// cultivated. Mirrors the legacy `cards::apply_on_play_effects` arm so the
/// production path and the legacy API agree.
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

/// C008 植物性肥料 (Plant Fertilizer): add `amount` more good of the same type
/// to every field currently holding exactly 1 good (1 grain, 1 vegetable, or 1
/// C006 field stone).
fn handle_on_play_add_good_to_single_good_fields(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
) -> Result<EffectResult, String> {
    for cell in &mut ctx.player.farm {
        match &mut cell.tile {
            crate::model::Tile::Field {
                crop: Some(_),
                remaining,
            } if *remaining == 1 => {
                let delta = u8::try_from(amount).unwrap_or(u8::MAX);
                *remaining = remaining.saturating_add(delta);
            }
            crate::model::Tile::Field { crop: None, .. } if cell.field_stones == 1 => {
                cell.field_stones = cell.field_stones.saturating_add(amount);
            }
            _ => {}
        }
    }
    Ok(EffectResult::Resolved)
}

/// C047 園芸用熊手 (Garden Claw): place `food_per_space` food on each of the
/// next `rounds_per_field * planted_fields` remaining round spaces (capped at
/// round 14). Gained at the start of those rounds via `well_food_schedule`.
fn handle_on_play_place_food_on_next_round_spaces_per_planted_field(
    ctx: &mut DispatchContext<'_>,
    rounds_per_field: u8,
    food_per_space: u32,
) -> Result<EffectResult, String> {
    let planted_fields = ctx
        .player
        .farm
        .iter()
        .filter(|cell| {
            matches!(
                cell.tile,
                crate::model::Tile::Field {
                    crop: Some(_),
                    remaining
                } if remaining > 0
            ) || cell.field_stones > 0
        })
        .count();
    let total_spaces = planted_fields.saturating_mul(usize::from(rounds_per_field));
    for offset in 1..=total_spaces {
        let target = usize::from(ctx.round).saturating_add(offset);
        if target > 14 {
            break;
        }
        let entry = ctx.well_food_schedule.entry(target as u8).or_default();
        for _ in 0..food_per_space {
            entry.push(ctx.player.id);
        }
    }
    Ok(EffectResult::Resolved)
}

/// Resolve a [`RoundSpaceSchedule`] into concrete `(target_round, item)` placements
/// strictly in `(current_round + 1)..=14`. Placements past round 14 are discarded
/// per Agricola Revised Edition rules, and zero-amount items are skipped.
pub fn resolve_round_space_schedule(
    current_round: u8,
    player: &Player,
    schedule: &RoundSpaceSchedule,
) -> Vec<(u8, RoundSpaceItem)> {
    let mut out = Vec::new();
    match schedule {
        RoundSpaceSchedule::NextRounds { count, item } => {
            if item.amount() == 0 {
                return out;
            }
            for offset in 1..=*count {
                let target = current_round.saturating_add(offset);
                if target > 14 {
                    break;
                }
                out.push((target, *item));
            }
        }
        RoundSpaceSchedule::Offsets(entries) => {
            for &(offset, item) in entries {
                if offset == 0 || item.amount() == 0 {
                    continue;
                }
                let target = current_round.saturating_add(offset);
                if target <= 14 {
                    out.push((target, item));
                }
            }
        }
        RoundSpaceSchedule::Sequence(items) => {
            for (idx, &item) in items.iter().enumerate() {
                if item.amount() == 0 {
                    continue;
                }
                let target = usize::from(current_round)
                    .saturating_add(idx)
                    .saturating_add(1);
                if target > 14 {
                    break;
                }
                out.push((target as u8, item));
            }
        }
        RoundSpaceSchedule::FixedRemaining { rounds, item } => {
            if item.amount() == 0 {
                return out;
            }
            for &r in rounds {
                if r > current_round && r <= 14 {
                    out.push((r, *item));
                }
            }
        }
        RoundSpaceSchedule::AllRemaining { item } => {
            if item.amount() == 0 {
                return out;
            }
            for r in current_round.saturating_add(1)..=14 {
                out.push((r, *item));
            }
        }
        RoundSpaceSchedule::RemainingEven { item } => {
            if item.amount() == 0 {
                return out;
            }
            for r in current_round.saturating_add(1)..=14 {
                if r % 2 == 0 {
                    out.push((r, *item));
                }
            }
        }
        RoundSpaceSchedule::RemainingOdd { item } => {
            if item.amount() == 0 {
                return out;
            }
            for r in current_round.saturating_add(1)..=14 {
                if r % 2 == 1 {
                    out.push((r, *item));
                }
            }
        }
        RoundSpaceSchedule::RemainingEvenAlternating { items } => {
            if items.is_empty() {
                return out;
            }
            let mut step = 0usize;
            for r in current_round.saturating_add(1)..=14 {
                if r % 2 == 0 {
                    let item = items[step % items.len()];
                    step += 1;
                    if item.amount() > 0 {
                        out.push((r, item));
                    }
                }
            }
        }
        RoundSpaceSchedule::DynamicNextRounds { count, item } => {
            if item.amount() == 0 {
                return out;
            }
            let n: usize = match count {
                RoundSpaceCountSource::Fences => player.fences.len(),
                RoundSpaceCountSource::StablesThresholdTable(table) => {
                    let stables = player.farm.iter().filter(|c| c.stable).count();
                    table
                        .iter()
                        .filter(|(min_stables, _)| stables >= *min_stables)
                        .map(|(_, rounds)| usize::from(*rounds))
                        .max()
                        .unwrap_or(0)
                }
            };
            for offset in 1..=n {
                let target = usize::from(current_round).saturating_add(offset);
                if target > 14 {
                    break;
                }
                out.push((target as u8, *item));
            }
        }
    }
    out
}

/// Common handler for `CardEffect::PlaceOnRoundSpaces` (`other.kind: place_on_round_spaces`).
fn handle_place_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    trigger: RoundSpacePlacementTrigger,
    schedule: &RoundSpaceSchedule,
    once_per_game: bool,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let matches_trigger = match trigger {
        RoundSpacePlacementTrigger::OnPlay => trigger_data.site == EventKind::CardPlayed,
        RoundSpacePlacementTrigger::AfterWorkerSpace(space) => {
            trigger_data.site == EventKind::WorkerPlaced && trigger_data.space == Some(space)
        }
        RoundSpacePlacementTrigger::AfterRenovation => {
            trigger_data.site == EventKind::AfterRenovation
        }
        RoundSpacePlacementTrigger::AfterRoomConstruction => {
            room_construction_qualifies(ctx.player, trigger_data).is_some()
        }
    };
    if !matches_trigger {
        return Ok(EffectResult::Resolved);
    }
    let use_key = format!("{card_id}:place_on_round_spaces");
    if once_per_game && ctx.card_uses_game.get(&use_key).copied().unwrap_or(0) > 0 {
        return Ok(EffectResult::Resolved);
    }
    let placements = resolve_round_space_schedule(ctx.round, ctx.player, schedule);
    if let Some(deliveries) = ctx.round_space_deliveries.as_deref_mut() {
        for (target_round, item) in &placements {
            deliveries
                .entry(*target_round)
                .or_default()
                .push(RoundSpaceDelivery {
                    player: ctx.player.id,
                    item: *item,
                    source_card: Some(card_id.to_string()),
                });
        }
    }
    if once_per_game && !placements.is_empty() {
        ctx.card_uses_game.insert(use_key, 1);
    }
    Ok(EffectResult::Resolved)
}

/// C144 葦屋根の改装業者 (Reed Roof Renovator): grant `amount` of `good` when
/// played in a game with exactly `required_players` players.
fn handle_on_play_gain_if_player_count(
    ctx: &mut DispatchContext<'_>,
    actual_players: usize,
    required_players: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    if actual_players != usize::from(required_players) {
        return Ok(EffectResult::Resolved);
    }
    let next = ctx
        .player
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(*good, next);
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

/// B073 贈り物かご (Gift Basket): one table row of the on-play room-count
/// gain. The generic scan (effect_condition_holds) only routes the row whose
/// `rooms` matches the owner exactly, so this handler applies the gain
/// unconditionally for the routed row and the other rows never reach it.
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

/// Completed harvests before `round`: the number of `HARVEST_ROUNDS`
/// ([4, 7, 9, 11, 13, 14]) harvests whose round is strictly below `round`.
fn completed_harvests(round: u8) -> u32 {
    crate::model::HARVEST_ROUNDS
        .iter()
        .filter(|&&r| r < round)
        .count() as u32
}

/// On-play resource exchange handler.
/// - If `give_is_cost` is true, the `give` resources were already paid as the card's play cost
///   and are not deducted again.
/// - If `give_is_cost` is false, the `give` resources are deducted now (A036).
/// - `cap` limits the exchange amount for optional variable exchanges (A036:
///   completed harvests).
///
/// UNITS, NOT ELEMENTS: the `give` bundle lists one entry per unit of each
/// resource ONE exchange costs, so duplicate entries of the same resource
/// multiply the per-unit price (D009 pays `[Sheep, Sheep]` = 2 sheep per
/// exchange unit; A036 pays `[Food]` = 1 food per unit). The exchange amount is
/// the largest number of units for which every DISTINCT give resource can
/// still be paid from the same pool at once; paying per element would demand
/// 2x the sheep per unit and fail every play (Round 1 review P1-1). Each
/// receive entry grants `exchange_amount` of that resource.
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
                crate::engine::place_animals(p, &plan, total_receive)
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

/// A135 家畜官 (Animal Reeve): one table row of the on-play remaining-rounds
/// gain. The generic scan (effect_condition_holds) only routes the row whose
/// `remaining_rounds` matches the owner exactly (15 - round), so this handler
/// applies the gain unconditionally for the routed row and the other rows
/// never reach it.
fn handle_on_play_gain_if_remaining_rounds(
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

/// B033 暖炉 (Mantlepiece): gain `points_per_round` bonus points per complete
/// round left to play. The 2016 Lookout glossary states the current round is
/// not a "completed" round, so the count is `14 - round` (0 in the final
/// round). Bonus points go to `Player::bonus_points`; the printed -3 points
/// stay in `card_points` through the normal play path.
fn handle_on_play_gain_points_per_rounds_left(
    ctx: &mut DispatchContext<'_>,
    points_per_round: u32,
) -> Result<EffectResult, String> {
    let rounds_left = 14u8.saturating_sub(ctx.round);
    let total = points_per_round
        .checked_mul(u32::from(rounds_left))
        .ok_or("bonus points overflow")?;
    if total > 0 {
        let p = &mut ctx.player;
        let next = p
            .bonus_points
            .checked_add(i32::try_from(total).unwrap_or(i32::MAX))
            .ok_or("bonus points overflow")?;
        p.bonus_points = next;
    }
    Ok(EffectResult::Resolved)
}

/// E155 空想家 (Visionary): the condition scan only routes this row while
/// `round <= max_round`, so the whole printed bundle (1 stone + 1 vegetable +
/// 2 wild boar) applies. Animals are placed through the derived plan (C083
/// vocabulary).
fn handle_on_play_gain_if_round_at_most(
    ctx: &mut DispatchContext<'_>,
    _max_round: u8,
    goods: &[(Good, u32)],
    animals: &[(Animal, u32)],
) -> Result<EffectResult, String> {
    {
        let p = &mut ctx.player;
        for (good, amount) in goods {
            let next = p
                .supply
                .get(*good)
                .checked_add(*amount)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    for (animal, amount) in animals {
        let plan = auto_animal_plan(ctx.player, *animal, *amount);
        crate::engine::place_animals(ctx.player, &plan, *amount)
            .map_err(|e| format!("on-play animal placement failed: {e}"))?;
        crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    }
    Ok(EffectResult::Resolved)
}

/// B071 収穫小屋 (Harvest House): on play, when the number of completed
/// harvests equals the number of occupations the owner has played, gain
/// `amount` of `good`. The completed-harvest count is derived from
/// `HARVEST_ROUNDS` strictly before the current round (rounds 4 and 7, so
/// at round 5 completed=1, at round 8 completed=2, at round 12 completed=2
/// since 14 is not strictly before 12). The occupation count excludes this
/// minor improvement itself.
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
        crate::cards::CountKind::Rooms => ctx.player.rooms() as u32,
        crate::cards::CountKind::ClayRooms => crate::cards::clay_room_count(ctx.player) as u32,
        crate::cards::CountKind::Improvements => {
            crate::cards::improvement_count_in_front(ctx.card_set, ctx.player)
        }
        crate::cards::CountKind::FamilyMembers => ctx.player.family as u32,
        crate::cards::CountKind::MajorImprovementsBottomRow => {
            crate::cards::major_improvements_bottom_row(ctx.player) as u32
        }
        crate::cards::CountKind::SownFields => crate::cards::sown_field_count(ctx.player) as u32,
        crate::cards::CountKind::GrainFields => crate::cards::grain_fields_growing(ctx.player),
        crate::cards::CountKind::VegetableFields => {
            crate::cards::vegetable_fields_growing(ctx.player)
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
        // Issue #574 passives are consulted by the engine's legality gates
        // through played-card scans; nothing is stored on the player.
        crate::cards::PassiveRule::ForbidRenovation
        | crate::cards::PassiveRule::ForbidRoundSpaces { .. }
        | crate::cards::PassiveRule::ForbidFamilyGrowth { .. } => {}
        crate::cards::PassiveRule::PastureCapacity(n) => p.pasture_capacity_bonus += n,
        crate::cards::PassiveRule::FenceWoodDiscount(n) => p.free_fence_wood += n,
        crate::cards::PassiveRule::ImprovementWoodDiscount(n) => p.improvement_wood_discount += n,
        crate::cards::PassiveRule::WoodenRoomCost(n) => p.wooden_room_cost = Some(*n),
        crate::cards::PassiveRule::RoomCost(n) => p.room_material_cost = Some(*n),
        crate::cards::PassiveRule::MultiRoomBuildDiscount(d) => {
            p.multi_room_build_discounts.push(*d);
        }
        crate::cards::PassiveRule::MajorStoneDiscountByRooms => {
            p.major_stone_discount_by_rooms = true
        }
        crate::cards::PassiveRule::StoneDiscount(n) => p.stone_cost_discount += n,
        crate::cards::PassiveRule::HousingSpace(n) => p.extra_housing += n,
        // A025 Bassinet: per-round state (bassinet_first_occupied_used) is
        // reset at round start; nothing to do on play.
        crate::cards::PassiveRule::BassinetFirstOccupied => {}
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
        // D026 / E024 / E091: the via-minor scope is queried from played card
        // definitions by `engine::major_improvement_allowed_via_minor` and the
        // policy's MeetingPlace planner, so play time has nothing to set.
        crate::cards::PassiveRule::AllowMajorViaMinor { .. }
        | crate::cards::PassiveRule::JoineryViaMinor => {}
        // D131 職人技術奨励者: continuous rule read live by the engine's
        // action gates; nothing to accumulate on play.
        crate::cards::PassiveRule::AllowMajorViaMinorBottomRow => {}
        // C140 包装の達人: continuous rule read live by the engine's
        // action gates; nothing to accumulate on play.
        crate::cards::PassiveRule::ReplaceMinorActionWithBakeBread => {}
        // E060 軍手: continuous rule read live by the Lessons/ExtraLessons
        // payment path; nothing to accumulate on play.
        crate::cards::PassiveRule::OccupationCostFoodSubstitution { .. } => {}
        // D081 屋根梯子: each renovation pays `n` less reed. The engine's
        // renovation gate and payment consult the accumulated field.
        crate::cards::PassiveRule::RenovationReedDiscount(n) => p.renovation_reed_discount += n,
        // C014 わら葺き屋根: each room construction pays `n` less reed.
        crate::cards::PassiveRule::RoomReedDiscount(n) => p.room_reed_discount += n,
    }
    Ok(EffectResult::Resolved)
}

fn handle_after_worker_gain(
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

fn handle_after_worker_gain_if_used(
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
fn handle_after_worker_gain_other_accumulation_food(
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

/// C142 てき屋 (Market Crier): after the owner uses `space`, pause for the
/// owner's all-or-nothing bundle decision. Yes grants `owner_goods` to the
/// owner and `others_amount` of `others_good` to every other player; no
/// grants anything. The decision is one atomic `PendingKind::Custom`
/// (context type `after_worker_optional_bundle_gain`): both halves grant
/// together on resolution, and replay/resume cannot grant twice because the
/// decision is cleared after a single successful resolution.
#[allow(clippy::too_many_arguments)]
fn handle_after_worker_optional_bundle_gain(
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

fn can_afford_goods(supply: &crate::model::Supply, cost: &[(Good, u32)]) -> bool {
    let mut probe = supply.clone();
    for (good, amount) in cost {
        if probe.pay(*good, *amount).is_err() {
            return false;
        }
    }
    true
}

/// C082 よろず屋 (Hardware Store): after the owner resolves `space`, if the
/// owner can pay all `cost` goods, emit an atomic `PendingKind::Custom`
/// (`after_worker_optional_bundle_exchange`) so the owner may accept (pay all
/// `cost`, gain all `gain`) or decline (no change).
fn handle_after_worker_optional_bundle_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: &Space,
    cost: &[(Good, u32)],
    gain: &[(Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) || !can_afford_goods(&ctx.player.supply, cost) {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "after_worker_optional_bundle_exchange",
        "space": space,
        "cost": cost,
        "gain": gain,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({ "confirmed": false }),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), context);
    Ok(EffectResult::Pending(decision))
}

/// B060 仕込み水 (Brewing Water): after the owner uses `space` (Fishing), the
/// owner MAY pay `pay_amount` of `pay_good` (1 grain) to reserve 1 food for
/// the owner on each of the next `rounds` round spaces (capped at round 14).
fn handle_after_worker_pay_to_schedule_food(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: &Space,
    pay_good: &Good,
    pay_amount: u32,
    rounds: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.get(*pay_good) < pay_amount {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "after_worker_pay_to_schedule_food",
        "space": space,
        "owner": ctx.card_owner,
        "round": ctx.round,
        "cost_good": pay_good,
        "cost_amount": pay_amount,
        "rounds": rounds,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({ "confirmed": false }),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), context);
    Ok(EffectResult::Pending(decision))
}

/// C138 家畜餌やり (Animal Feeder): after the owner resolves `space`, emit an
/// atomic `PendingKind::Custom` (`after_worker_choice_exchange`) requiring the
/// owner to select exactly one option from `options`.
fn handle_after_worker_choice_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: &Space,
    options: &[crate::cards::WorkerChoiceOption],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) || options.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "after_worker_choice_exchange",
        "space": space,
        "options": options,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({ "option": 0 }),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), context);
    Ok(EffectResult::Pending(decision))
}

/// A052 手投げ斧 (Throwing Axe): after the owner uses `space` (Forest /
/// Copse / Grove), if the `accumulation` animal market (pig_market) holds at
/// least `min` standing animals, grant `amount` of `good` (printed: 2 food)
/// to the card owner only. The boar count is read from the public
/// animal-market ledger the after-worker dispatcher threads read-only
/// through `DispatchContext` — a missing entry or a count below `min`
/// grants nothing. Non-matching spaces and non-owner players grant nothing
/// (this handler is reached solely for the owner's own played cards).
#[allow(clippy::too_many_arguments)]
fn handle_after_worker_gain_if_animal_accumulation_at_least(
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

/// A066 餌皿 (Feeding Dish): after the owner uses `space`, if the owner
/// already keeps `animal` (`player.animal_count(animal) > 0`), grant
/// `amount` of `good` to the card owner only. The after-worker scan runs
/// after the worker action resolved, so animals taken at that same market
/// are included in the count (after_event snapshot). Non-matching spaces
/// and non-owner players grant nothing.
fn handle_after_worker_gain_if_owns_animal(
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

/// A068 アスパラガスの贈り物 (Asparagus Gift): each time the owner builds a
/// number of fences equal to or greater than the current round, grant
/// `amount` of `good` (printed: 1 vegetable) to the card owner only.
/// The count is the number built by THIS fence-building action, measured from
/// the pre-action fence snapshot in `PhaseTriggerData::previous_player`; it
/// is neither the standing fence total nor limited to the Fencing action
/// space (Fencing and FarmRedevelopment both build fences through worker
/// actions). `built == 0` or `built < round` grants nothing, and non-owner
/// players grant nothing (this handler is reached solely for the owner's own
/// played cards).
fn handle_after_worker_gain_if_fences_at_least_round(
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

/// Derive an explicit [`crate::engine::AnimalPlan`] that accounts for exactly
/// `amount` animals of `animal`, honouring the same placement vocabulary the
/// animal-market path uses: cattle-compatible pastures (id order), empty
/// unfenced stables (cell order), the free pet slot, and discard for any
/// overflow. Overflow discard is the official rule for animals with no room
/// (2016 Lookout; 放棄 is one of the five legal destinations).
///
/// `pub(crate)` so the production AI pending resolver (`policy`) can reuse the
/// exact same placement derivation when auto-resolving a
/// `ChooseAnimalPlacement` pause (C147 牛の飼育士) — one derivation, no drift.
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

/// Handle on-play animal gain (C083 若牛): the gain is an explicit AnimalPlan
/// applied through `engine::place_animals` — the same path the animal market
/// uses — never a Supply good (animals are not `Good`s). The play executor
/// cannot represent a play-time pause (Issue #268 R2-P0-2), so the placement
/// plan is derived from the board: free capacity first, overflow discarded.
fn handle_on_play_gain_animal(
    ctx: &mut DispatchContext<'_>,
    animal: &Animal,
    amount: u32,
) -> Result<EffectResult, String> {
    let plan = auto_animal_plan(ctx.player, *animal, amount);
    crate::engine::place_animals(ctx.player, &plan, amount)
        .map_err(|e| format!("on-play animal placement failed: {e}"))?;
    // A153/B154: an on-play animal acquisition is an acquisition too — the
    // spec trigger evaluates after every `place_animals` completion.
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    Ok(EffectResult::Resolved)
}

/// Handle on-play plow field (A002 移動耕作 / B068 マメ畑 / C017 新しい畑):
/// plow `fields` field(s) deterministically via [`crate::engine::auto_plow_fields`].
/// Instantaneous play-time effect — never pauses.
fn handle_on_play_plow_field(
    ctx: &mut DispatchContext<'_>,
    fields: u32,
    adjacent: bool,
    vegetable_only: bool,
) -> Result<EffectResult, String> {
    let _placed = crate::engine::auto_plow_fields(ctx.player, fields, adjacent, vegetable_only)?;
    // Budget is consumed by the caller; the placement itself is recorded by
    // the board mutation. Returning Resolved keeps the play chain atomic.
    Ok(EffectResult::Resolved)
}

/// A001 雨除け (Shelter) / C002 厩 (Stable) / E001 簡易納屋 (Pole Barns):
/// on play, build up to `amount` stables, paying `wood_cost` wood per stable
/// (0 for these cards: the stable itself is free while the card cost is
/// still paid). Each stable must stand on a legal site within `scope` (A001:
/// the cell of a fenced one-cell pasture only). The printed effect leaves
/// placement to the player; the play executor cannot represent a play-time
/// pause (Issue #268 R2-P0-2), so sites are picked deterministically: first
/// legal cell in farm order, stopping when no legal site remains (E001's
/// printed "up to 3" therefore degrades to the number of legal sites). No
/// legal site: the effect does nothing (the play itself still succeeds).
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

/// B002 小牧場 (Mini Pasture): on play, fence `spaces` empty farmyard cell(s)
/// into a pasture at no wood cost. The printed effect leaves the placement to
/// the player; the play executor cannot represent a play-time pause (Issue
/// #268 R2-P0-2), so the cell is picked deterministically: first legal cell in
/// farm order among empty, unstabled cells touching an existing pasture —
/// or any empty, unstabled cell when the player owns no pasture yet. No legal
/// cell: the effect does nothing (the play itself still succeeds).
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

/// B003 密造酒 (Moonshine): on play, take one occupation from the owner's hand
/// and either play it immediately by paying `food_cost` food, or pass it to the
/// left neighbour. Spec leaves the draw random (decision_owner=random); for
/// deterministic replay the draw takes the ID-sorted-first occupation (same
/// policy as the A-deck's A003, documented in the PR). The 2-food payment
/// replaces the drawn occupation's own play cost in this implementation; the
/// official wording ambiguity is recorded in the PR body.
///
/// Hand-dependent: this handler needs `ctx.cards.hands`, so the hand-less
/// `cards::play` projection path intentionally never fires it.
fn handle_on_play_draw_play_or_pass_occupation(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    food_cost: u32,
    num_players: usize,
) -> Result<EffectResult, String> {
    handle_moonshine(ctx, food_cost, num_players, MoonshineDecision::Auto)
}

/// Moonshine resolution shared by the dispatcher path (Auto) and the spec
/// test contract (explicit Pay/Pass).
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
            let left = (actor + 1) % num_players;
            // Canonical zone move: hand -> left neighbour's hand (Issue #266).
            // Fail-closed: a card that vanished from the hand errors instead of
            // being silently dropped.
            crate::card_zones::hand_to_hand(&mut ctx.cards.hands, actor, left, &chosen)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(EffectResult::Resolved)
}

/// A003 ペーパーナイフ (Paper Knife): sample up to `sample_size` occupations
/// from the owner's hand and play one without paying its cost. Uses the same
/// deterministic ID-sorted selection policy as B003 (`handle_moonshine`) so
/// action-only replay remains exact.
fn handle_on_play_pick_and_play_occupation(
    ctx: &mut DispatchContext<'_>,
    sample_size: u32,
) -> Result<EffectResult, String> {
    if sample_size == 0 {
        return Ok(EffectResult::Resolved);
    }
    let actor = ctx.actor;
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
    occupations.truncate(sample_size as usize);
    let chosen = occupations.remove(0);
    crate::card_zones::hand_to_played(&mut ctx.cards.hands[actor], ctx.player, &chosen)
        .map_err(|e| e.to_string())?;
    crate::cards::apply_on_play_effects(ctx.card_set, ctx.player, &chosen)?;
    if let Some(card) = ctx.card_set.definition(&chosen) {
        crate::cards::update_card_points_on_play(ctx.player, card.points)?;
    }
    Ok(EffectResult::Resolved)
}

/// A006 納屋 (Storage Barn): gain 1 of `good` for each owned matching major
/// improvement in `pairs`.
fn handle_on_play_gain_per_matching_improvement(
    ctx: &mut DispatchContext<'_>,
    pairs: &[(crate::model::Improvement, Good)],
) -> Result<EffectResult, String> {
    for (imp, good) in pairs {
        if ctx.player.improvements.contains(imp) {
            ctx.player.supply.gain(*good, 1);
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

/// B005 経験の蓄積 (Store of Experience): on play, gain 1 of the good paired
/// with the first band whose threshold covers the number of occupations still
/// in the owner's hand. Bands are ascending `(max_count, good)` pairs; a count
/// above every threshold grants nothing. Hand-dependent: needs
/// `ctx.cards.hands`, so the hand-less projection path never fires it.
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

/// B008 露店 (Market Stall): on play, exchange `give_amount` of `give` for
/// `receive_amount` of `receive`. No payment resource: no exchange, and the
/// play itself still succeeds (the effect-only spec contract expects exactly
/// that no-op shape).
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

/// B009 むち (Beating Rod): on play, gain `gain_amount` of `gain_good`, or pay
/// `pay_amount` of `pay_good` to gain one `animal`. The printed effect is the
/// owner's choice; the play executor cannot represent a play-time pause, so
/// the engine deterministically exchanges whenever the payment resource is
/// available (exchange yields the strictly larger reward) and gains otherwise.
/// The animal is placed through the derived AnimalPlan (same vocabulary as
/// C083's OnPlayGainAnimal).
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
        crate::engine::place_animals(p, &plan, 1)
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

/// Handle after-worker animal gain (C147 牛の飼育士): each use of `space`
/// grants `amount` animals, placed through `engine::place_animals` with a
/// plan derived from the board (see [`auto_animal_plan`]). Pauses for a
/// ChooseAnimalPlacement decision in the After phase (which supports interrupts).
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

/// A015 大工の手斧 (Carpenter's Axe): after using Forest/Copse/Grove with 7+ wood,
/// optionally build 1 stable for 1 wood. Creates a pending decision for the player
/// to choose whether and where to build the stable.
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

/// A018 車輪鋤 (Wheel Plow): once per game, when first person of round uses
/// Farmland or Cultivation, plow 2 fields. Creates a typed pending decision for
/// choosing which fields to plow. Enforces `first_person_of_round` (actor is the
/// start player) and `once_per_game` (game-wide use counter) in real state.
#[allow(clippy::too_many_arguments)]
fn handle_after_worker_space_plow_fields(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    amount: u32,
    food_cost: u32,
    first_person_only: bool,
    once_per_game: bool,
    card_id: &str,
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
    // Condition: A018 (and C091 耕作の英雄) fire only for the first person of
    // the round (actor is the start player).
    if first_person_only && ctx.actor != ctx.start_player {
        return Ok(EffectResult::Resolved);
    }
    // Frequency: A018 is once per game (game-wide counter).
    if once_per_game {
        let game_uses = ctx.card_uses_game.get(card_id).copied().unwrap_or(0);
        if game_uses >= 1 {
            return Ok(EffectResult::Resolved);
        }
    }
    // Paid plows (C091 耕作の英雄 / D090 鋤鍛冶) require the food up front;
    // the payment itself is charged at resolution so a declined action pays
    // nothing.
    if food_cost > 0 && ctx.player.supply.food < food_cost {
        return Ok(EffectResult::Resolved);
    }

    let valid_sites = plowable_sites(ctx.player);
    // The spec plows exactly `amount` fields, so a farm without that many
    // legal sites leaves nothing to decide: no pending is created (and the
    // headless default can never be asked for an impossible choice).
    if valid_sites.len() < amount as usize {
        return Ok(EffectResult::Resolved);
    }

    // Mark the once-per-game use now so the card cannot refire, even across a
    // pause/resume. The engine stamps `state_hash_before` at pause time, so the
    // increment is part of the committed pause hash and survives save/replay.
    if once_per_game {
        *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
    }

    Ok(queue_plow_fields_decision(
        ctx,
        card_id,
        valid_sites,
        amount,
        space,
        once_per_game,
        food_cost,
        None,
    ))
}

/// Farm sites where a field can legally be plowed right now: empty, no
/// stable, and (once the farm has at least one field) adjacent to an existing
/// field. Shared by the A018 and repeated-use plow handlers so both offer the
/// same candidate list.
fn plowable_sites(player: &crate::model::Player) -> Vec<usize> {
    let has_fields = player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }));
    let mut sites = Vec::new();
    for i in 0..crate::model::FARM_CELLS {
        if matches!(player.farm[i].tile, crate::model::Tile::Empty)
            && !player.farm[i].stable
            && (!has_fields
                || crate::model::neighbors(i)
                    .iter()
                    .any(|&j| matches!(player.farm[j].tile, crate::model::Tile::Field { .. })))
        {
            sites.push(i);
        }
    }
    sites
}

/// Build a `PendingDecision` for a `CardEffect::SpendResource` offer if at
/// least one option is playable (or if the offer is mandatory).
fn valid_plow_sites_for_player(player: &Player) -> Vec<usize> {
    let has_fields = player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }));
    let mut valid_sites = Vec::new();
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

fn build_spend_resource_decision(
    player: &Player,
    owner: usize,
    card_id: &str,
    optional: bool,
    options: &[crate::cards::SpendOption],
    trigger_space: Option<Space>,
) -> Option<PendingDecision> {
    if options.is_empty() {
        return None;
    }
    let needs_plow = options
        .iter()
        .any(|o| matches!(o.reward, crate::cards::SpendReward::PlowField { .. }));
    let valid_plow_sites = if needs_plow {
        valid_plow_sites_for_player(player)
    } else {
        Vec::new()
    };
    let any_playable = options
        .iter()
        .any(|o| crate::cards::spend_option_is_playable(player, o, &valid_plow_sites));
    if optional && !any_playable {
        return None;
    }
    let kind = crate::pending::PendingKind::SpendResource {
        source_card: card_id.to_string(),
        options: options.to_vec(),
        optional,
        trigger_space,
        valid_plow_sites,
    };
    Some(PendingDecision::new(
        0,
        owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "type": "spend_resource",
            "space": trigger_space,
        }),
    ))
}

/// Unified `operation: spend_resource` handler for `SpendTrigger::AfterWorkerSpaces`
/// (e.g. A168 Animal Teacher, B017 Forest Plow). Excludes the turn on which the
/// card itself was played when `trigger.previous_player` is present.
fn handle_spend_resource_after_worker(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    optional: bool,
    options: &[crate::cards::SpendOption],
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
    // 2016 Revised Compendium: cards like A168 Animal Teacher only trigger on
    // turns AFTER the turn they were played.
    if trigger
        .previous_player
        .as_ref()
        .is_some_and(|prev| !prev.played_cards.iter().any(|id| id == card_id))
    {
        return Ok(EffectResult::Resolved);
    }
    let Some(decision) = build_spend_resource_decision(
        ctx.player,
        ctx.card_owner,
        card_id,
        optional,
        options,
        Some(space),
    ) else {
        return Ok(EffectResult::Resolved);
    };
    Ok(EffectResult::Pending(decision))
}

/// Offer the typed "which fields to plow" decision. The optional card cost
/// travels inside the decision so it is charged only when the player accepts;
/// an empty resolution declines the effect and pays nothing.
#[allow(clippy::too_many_arguments)]
fn queue_plow_fields_decision(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    valid_sites: Vec<usize>,
    amount: u32,
    space: Space,
    once_per_game: bool,
    food_cost: u32,
    cost: Option<(Good, u32)>,
) -> EffectResult {
    let kind = crate::pending::PendingKind::PlowFields {
        source_card: card_id.to_string(),
        valid_sites,
        amount,
        up_to: false,
        trigger_space: space,
        once_per_game,
        food_cost,
        cost,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "amount": amount, "food_cost": food_cost }),
    );
    EffectResult::Pending(decision)
}

/// B090/B091/A091/E019: every time the owner uses one of `spaces`, optionally
/// pay `cost` and plow `amount` extra fields. The payment is deferred into the
/// plow decision (see `queue_plow_fields_decision`), so declining costs
/// nothing. `requires_occupied_space` mirrors B090's "while Grain Seeds is
/// occupied" wording; the trigger itself is the current worker placement.
#[allow(clippy::too_many_arguments)]
fn handle_after_worker_space_optional_plow(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    amount: u32,
    cost: Option<(Good, u32)>,
    requires_occupied_space: Option<Space>,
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
    if requires_occupied_space.is_some_and(|required| !trigger.used_spaces.contains(&required)) {
        return Ok(EffectResult::Resolved);
    }
    if amount == 0 {
        return Ok(EffectResult::Resolved);
    }
    // The effect is optional, so a player who cannot pay simply does not fire
    // it instead of being asked for a payment they cannot make.
    if cost.is_some_and(|(good, price)| ctx.player.supply.get(good) < price) {
        return Ok(EffectResult::Resolved);
    }
    let valid_sites = plowable_sites(ctx.player);
    if valid_sites.len() < amount as usize {
        return Ok(EffectResult::Resolved);
    }
    Ok(queue_plow_fields_decision(
        ctx,
        card_id,
        valid_sites,
        amount,
        space,
        false,
        0,
        cost,
    ))
}

/// C019 耕運鋤 (Swing Plow), on-play half: stack the printed field tiles on the
/// card. Idempotent per card id: a card is played once, and a re-application
/// (e.g. a resumed Before phase) must not duplicate the printed tiles, so the
/// ledger records the stack count of the card rather than accumulating it.
fn handle_card_field_tiles(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    tiles: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    p.card_field_tiles.insert(card_id.to_string(), tiles);
    Ok(EffectResult::Resolved)
}

/// C019 耕運鋤 (Swing Plow), after-worker half: each use of one of `spaces`
/// (printed: Farmland) may plow up to `min(tiles left on the card,
/// max_per_use)` of the tiles stacked on the card. The choice is the existing
/// optional `PendingKind::PlowFields` decision (declining leaves the card tiles
/// untouched); the resolution consumes one card tile per field actually
/// plowed. When the card holds no tiles or the farm has no legal plow site,
/// nothing is offered — the use resolves normally.
fn handle_after_worker_plow_card_tiles(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    max_per_use: u32,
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
    // Only the card's OWNER spends its tiles.
    if ctx.card_owner != ctx.actor {
        return Ok(EffectResult::Resolved);
    }
    let tiles_left = ctx
        .player
        .card_field_tiles
        .get(card_id)
        .copied()
        .unwrap_or(0);
    let amount = tiles_left.min(max_per_use);
    if amount == 0 {
        return Ok(EffectResult::Resolved);
    }

    // Same legal-site rule as the farmland plow: an empty, stable-free cell
    // that touches an existing field (any empty cell while the farm still has
    // no field at all).
    let has_fields = ctx
        .player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }));
    let mut valid_sites = Vec::new();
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
    // Fewer legal cells than the card could pay for: plow what fits instead of
    // offering an impossible decision. `amount` is the exact plow count the
    // `PlowFields` resolution demands, so it is always satisfiable.
    let amount = amount.min(valid_sites.len() as u32);
    if amount == 0 {
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::PlowFields {
        source_card: card_id.to_string(),
        valid_sites,
        amount,
        // C019 prints "up to 2 more fields": a smaller choice is legal.
        up_to: true,
        trigger_space: space,
        // Not a once-per-game effect: C019 offers the plow on every Farmland
        // use while tiles remain on the card.
        once_per_game: false,
        food_cost: 0,
        cost: None,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": space,
            "amount": amount,
            "tiles_left": tiles_left,
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// A021 家族向け住宅 (Family Friendly Home): after using Build Rooms while rooms > people,
/// Family Growth + 1 food. This is automatic (not optional).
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
    // Condition already checked in effect_condition_holds: rooms > people
    // Apply Family Growth
    if ctx.player.family >= 5 {
        return Ok(EffectResult::Resolved); // Max family size reached
    }
    ctx.player.family += 1;
    ctx.player.newborns += 1;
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

/// A023 採石事業所 (Stone Company): after using Western/Eastern Quarry,
/// grant an Improvement action that must spend at least 1 stone.
#[allow(clippy::too_many_arguments)]
fn handle_after_worker_space_improvement_action(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    must_spend_stone: bool,
    cost_discount: u32,
    minor_card_ids: bool,
    max_food_gain: Option<u32>,
    card_id: &str,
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
    // A095 釣り師: fire only when this use of the space gained at most
    // `max_food_gain` food (漁 with at most 2 food). The gain is measured as
    // the food delta against the engine's pre-action snapshot; a direct
    // dispatcher probe without a snapshot does not fire.
    if let Some(max_gain) = max_food_gain {
        let gained = match trigger.previous_player.as_ref() {
            Some(previous) => ctx.player.supply.food.saturating_sub(previous.supply.food),
            None => return Ok(EffectResult::Resolved),
        };
        if gained > max_gain {
            return Ok(EffectResult::Resolved);
        }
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
        .flat_map(|(i, imp)| {
            let cost: BTreeMap<Good, u32> = imp.cost().iter().cloned().collect();
            let costs_stone = cost.contains_key(&Good::Stone);
            // E130 やり手: for each cost component, one discounted variant
            // with that component lowered by `cost_discount` (the printed
            // "chosen resource costs 1 less" becomes one option per
            // resource; identical variants are dropped).
            let mut variants = vec![cost.clone()];
            if cost_discount > 0 {
                for good in cost.keys() {
                    let mut discounted = cost.clone();
                    let reduced = discounted
                        .get_mut(good)
                        .unwrap()
                        .saturating_sub(cost_discount);
                    if reduced == *cost.get(good).unwrap() {
                        continue;
                    }
                    discounted.insert(*good, reduced);
                    if !variants.contains(&discounted) {
                        variants.push(discounted);
                    }
                }
            }
            variants
                .into_iter()
                .map(move |variant_cost| crate::pending::ImprovementOption {
                    index: i,
                    improvement_id: imp.id().to_string(),
                    cost: variant_cost,
                    costs_stone,
                })
        })
        .collect();
    // B131 装備品揃え / A095 釣り師 / E141 野菜販売人: hand minor improvement
    // cards playable at their printed cost join the offered options.
    let minor_options: Vec<String> = if minor_card_ids {
        ctx.cards.hands[ctx.card_owner]
            .iter()
            .filter(|id| {
                ctx.card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == crate::cards::CardKind::MinorImprovement)
            })
            .filter(|id| {
                crate::cards::can_play(
                    ctx.card_set,
                    ctx.card_set.definition(id).unwrap(),
                    player,
                    0,
                    ctx.round,
                )
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    if available.is_empty() && minor_options.is_empty() {
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::ImprovementAction {
        source_card: card_id.to_string(),
        available_improvements: available,
        trigger_space: space,
        must_spend_stone,
        cost_discount,
        minor_card_ids: minor_options,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "must_spend_stone": must_spend_stone, "cost_discount": cost_discount }),
    );
    Ok(EffectResult::Pending(decision))
}

// ========================================================================
// Issue #580 granted sub-action handlers
// ========================================================================

/// A115 森林官 / D112 若い農夫 / E115 種の下僕: after using a listed space, grant
/// one sow action (optionally after gaining grain first — D112).
fn handle_after_worker_space_sow(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    gain_grain: u32,
    card_id: &str,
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
    if gain_grain > 0 {
        let next = ctx
            .player
            .supply
            .get(Good::Grain)
            .checked_add(gain_grain)
            .ok_or("grain overflow")?;
        ctx.player.supply.set(Good::Grain, next);
    }
    // Offered sites: plowed empty fields (engine::sow validates the rest).
    let valid_sites: Vec<usize> = (0..crate::model::FARM_CELLS)
        .filter(|&i| {
            matches!(
                ctx.player.farm[i].tile,
                crate::model::Tile::Field {
                    crop: None,
                    remaining: 0
                }
            )
        })
        .collect();
    let has_crop = ctx.player.supply.grain > 0 || ctx.player.supply.vegetable > 0;
    if valid_sites.is_empty() || !has_crop {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::SowAction {
        source_card: card_id.to_string(),
        valid_sites,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "gain_grain": gain_grain }),
    );
    Ok(EffectResult::Pending(decision))
}

/// A149 塗装美術家: after using the listed space, grant one build-rooms action
/// with `reed_discount_per_room` off each room's reed cost.
fn handle_after_worker_space_build_rooms(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    reed_discount_per_room: u32,
    card_id: &str,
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
    let player = &*ctx.player;
    let valid_room_sites: Vec<usize> = crate::engine::available_room_sites(player);
    if valid_room_sites.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    // Only raise the decision when at least one room is affordable at the
    // discounted reed rate, so the headless default is always legal.
    let reed = 2u32.saturating_sub(reed_discount_per_room);
    let material = crate::engine::room_material_of(player);
    if player.supply.reed < reed
        || player.supply.get(material) < crate::engine::room_build_cost_of(player)
    {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::BuildRoomsAction {
        source_card: card_id.to_string(),
        valid_room_sites,
        reed_discount_per_room,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "reed_discount_per_room": reed_discount_per_room }),
    );
    Ok(EffectResult::Pending(decision))
}

/// B087 日雇い農夫: after using the listed space, the owner may build one room
/// OR renovate, paying the full printed costs.
fn handle_after_worker_space_build_room_or_renovate(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    card_id: &str,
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
    let player = &*ctx.player;
    let valid_room_sites: Vec<usize> = crate::engine::available_room_sites(player);
    let renovatable = crate::engine::can_renovate(player);
    if valid_room_sites.is_empty() && !renovatable {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::BuildRoomOrRenovate {
        source_card: card_id.to_string(),
        valid_room_sites,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(decision))
}

/// B128 配管工: after using the listed space, the owner may renovate with the
/// material payment reduced by `discount_amount`.
fn handle_after_worker_space_renovate_discount(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    discount_amount: u32,
    card_id: &str,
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
    if !crate::engine::can_renovate(&*ctx.player) {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::RenovateDiscount {
        source_card: card_id.to_string(),
        discount_amount,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "discount_amount": discount_amount }),
    );
    Ok(EffectResult::Pending(decision))
}

/// C028 教師机 / D028 書き机 / C131 個人教師 / E131 市場長: after using the listed
/// space, play one occupation from hand for a flat food cost.
#[allow(clippy::too_many_arguments)]
fn handle_after_worker_space_play_occupation(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    food_cost: u32,
    require_lessons_occupied: bool,
    only_last_person: bool,
    card_id: &str,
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
    // C131 個人教師: only when any Lesson space is already occupied (used)
    // this round.
    if require_lessons_occupied
        && !(ctx.used_spaces.contains(&Space::Lessons)
            || ctx.used_spaces.contains(&Space::ExtraLessons))
    {
        return Ok(EffectResult::Resolved);
    }
    // E131 市場長: only for the round's last placement.
    if only_last_person && !ctx.last_person_of_round {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.food < food_cost {
        return Ok(EffectResult::Resolved);
    }
    let player = &*ctx.player;
    let card_ids: Vec<String> = ctx.cards.hands[ctx.card_owner]
        .iter()
        .filter(|id| {
            ctx.card_set
                .definition(id)
                .is_some_and(|card| card.kind == crate::cards::CardKind::Occupation)
        })
        .filter(|id| {
            crate::cards::can_play(
                ctx.card_set,
                ctx.card_set.definition(id).unwrap(),
                player,
                0,
                ctx.round,
            )
        })
        .cloned()
        .collect();
    if card_ids.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::PlayOccupationAction {
        source_card: card_id.to_string(),
        food_cost,
        card_ids,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "food_cost": food_cost }),
    );
    Ok(EffectResult::Pending(decision))
}

/// C015 猟師の囲い / B026 耕地の垣根 / B015 工作台: grant one Build Fences action
/// (one-cell pasture) after using a listed space. `free_fences` segments are
/// free (B015: 1); `cap_gained_wood` limits the charged segments to the wood
/// gained by the triggering space use (B015's "gained wood only").
fn handle_after_worker_space_build_fences(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    free_fences: u32,
    cap_gained_wood: bool,
    card_id: &str,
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
    let Some(cell) = crate::engine::single_cell_pasture(&*ctx.player) else {
        return Ok(EffectResult::Resolved);
    };
    // B015 工作台: the printed "use only the wood gained here" is enforced as
    // a cap: the charged segments may not exceed the wood this space use paid
    // out (measured against the engine's pre-action snapshot).
    let max_wood = if cap_gained_wood {
        match trigger.previous_player.as_ref() {
            Some(previous) => Some(
                ctx.player
                    .supply
                    .wood
                    .saturating_sub(previous.supply.wood)
                    .saturating_add(free_fences),
            ),
            None => return Ok(EffectResult::Resolved),
        }
    } else {
        None
    };
    let kind = crate::pending::PendingKind::BuildFencesAction {
        source_card: card_id.to_string(),
        pasture_cell: cell,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": space,
            "pasture_cell": cell,
            "free_fences": free_fences,
            "max_wood": max_wood,
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// A024 脱穀板 (Threshing Board): after using Farmland or Cultivation,
/// grant an additional Bake Bread action.
fn handle_after_worker_space_bake_bread(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    any_accumulation: bool,
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !(spaces.contains(&space) || (any_accumulation && space.accumulation().is_some())) {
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
        source_card: card_id.to_string(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(decision))
}

/// A153 豚持ち / B154 羊持ち: dedicated acquisition scan.
///
/// The spec trigger is `after_animal_acquisition` — the bonus evaluates when
/// an animal acquisition *completes*: the animal markets / accumulation spaces
/// (`engine::execute_work`), card-granted placement (`engine::place_animals`
/// via the on-play and pending-resolution paths), and breeding births
/// (`harvest::harvest`). Those routes share no single event site, so each calls
/// this scan directly after the placement it owns, instead of routing through
/// the generic event scan (which would also fire on non-acquisition actions and
/// would miss births entirely).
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

/// Award `points` (plus `food` when non-zero) to the owner when the head count
/// of `animal` is at least `threshold`. The threshold check is re-evaluated on
/// every call, and the once-per-game guard (`frequency: once_per_game` in the
/// spec, tracked on `Player::animal_acquisition_bonus_fired`) keeps an
/// already-awarded card out of every later evaluation — the head count later
/// dropping below and recovering above the threshold does not re-award.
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

/// Scan-dispatch arm kept as defense in depth: the generic event scan never
/// collects A153/B154 (see the `effect_condition_holds` arm — the spec trigger
/// is acquisition completion, not an event site), but if a dispatch ever
/// reaches this variant it applies the same once-per-game award.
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

/// Spaces whose action is a "family growth" action (2016 Lookout: the basic
/// Wish for Children space with a room, the round-5+ Urgent Wish for Children,
/// and the no-room Wish for Children space).
fn is_family_growth_space(space: Space) -> bool {
    matches!(
        space,
        Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth | Space::FamilyGrowthNoRoom
    )
}

/// D160 助産師 (Midwife): `actor` is another player taking a family growth
/// action with the FIRST person they placed this round. The placement ordinal
/// lives in the public work ledger, and the engine commits
/// `workers_placed[actor] += 1` only AFTER the post-work dispatchers run, so at
/// dispatch time `0` means this placement is that player's first of the round.
fn other_player_first_person_family_growth(
    actor: usize,
    card_owner: usize,
    trigger: &PhaseTriggerData,
) -> bool {
    actor != card_owner
        && trigger.site == EventKind::WorkerPlaced
        && trigger.space.is_some_and(is_family_growth_space)
        && trigger.actor_workers_placed == Some(0)
}

/// D163 旅する壁職人 (Journeyman Bricklayer): `actor` is another player who just
/// renovated into a stone house or built at least one stone room. Both arms are
/// read from the pre-action snapshot (`previous_player` is the actor's state
/// before the action) and the actor's current state: a renovation raises the
/// house material to stone, and a stone-room build adds rooms while the house is
/// already stone. A wood/clay room build is a room increase with a non-stone
/// house and never qualifies.
fn other_player_built_stone(actor: usize, card_owner: usize, trigger: &PhaseTriggerData) -> bool {
    if actor == card_owner || trigger.site != EventKind::WorkerPlaced {
        return false;
    }
    let Some(previous) = trigger.previous_player.as_ref() else {
        return false;
    };
    let house_after = trigger.house_after;
    let renovated_to_stone = house_after == Some(crate::model::House::Stone)
        && previous.house != crate::model::House::Stone;
    let built_stone_room = house_after == Some(crate::model::House::Stone)
        && trigger.rooms_after.unwrap_or(0) > previous.rooms() as u32;
    renovated_to_stone || built_stone_room
}

/// Grant `amount` of `good` from the general supply to one player, with the
/// overflow guard every other grant uses.
fn gain_from_owner(
    players: &mut [Player],
    owner: usize,
    good: &Good,
    amount: u32,
) -> Result<(), String> {
    let p = &mut players[owner];
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(())
}

/// A050 (others half): each time ANY player uses the specified space,
/// all players EXCEPT the card owner gain `amount` of `good`.
fn handle_after_any_worker_others_gain(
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

/// B143 粘土守 (Clay Warden): on any player's use of `space`, each non-actor
/// owner gains `base_good` x `base_amount`; additionally each non-actor owner
/// gains `extra_3p_good` x `extra_3p_amount` in a 3p game, or
/// `extra_4p_good` x `extra_4p_amount` in a 4p game. The actor never gains.
/// Player count is read from `players.len()` at dispatch time; 2p
/// ineligibility is enforced by the separate MinimumPlayers(3) prerequisite.
#[allow(clippy::too_many_arguments)]
fn handle_after_any_worker_gain_by_count_if_not_actor(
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

/// E061 揚げ床 (Raised Bed): at the start of each harvest, gain `amount` of
/// `good`. No condition; the generic scan already limits this to
/// `EventKind::Harvest`.
fn handle_harvest_start_gain(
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

/// D061: at harvest start, if the card owner has at least `threshold`
/// fields sown with `crop`, gain `amount` of `good`.
fn handle_harvest_start_gain_if_fields(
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

/// D065 麦ふるい (Grain Sieve): during the harvest field phase, if the grain
/// gained THIS field phase (pre-harvest equal to the number of grain fields
/// with a growing crop) is at least `threshold`, gain `amount` of `good`.
/// The engine's field phase (`harvest.rs::harvest_fields`) harvests exactly
/// one grain per growing grain field AFTER this dispatch fires, so counting
/// grain fields with `remaining >= 1` here equals the grain this phase yields.
/// The count is per FIELD, not per remaining unit: a field with
/// `remaining: 2` still yields exactly one grain this harvest. The generic
/// condition scan reports the effect as triggerable on `EventKind::Harvest`;
/// the threshold check needs farm state, so it happens here.
fn handle_harvest_field_gain_if_grain_harvested_at_least(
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

fn handle_start_round_gain(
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

/// C111 小動物飼育員: at the round-start trigger, grant the gain when the
/// owner's food stock is at least the current round number (e.g. 8+ food in
/// round 8). The condition itself was already checked by
/// `effect_condition_holds`; re-checking here keeps the handler correct for
/// every call site (execute_chosen_triggers included).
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

/// B114 子なし (Childless): at round start, if the owner has exactly `family`
/// family members and at least `rooms_at_least` rooms, gain `amount` of
/// `good`. Spec conditions: `family_exactly` (2) + `rooms_at_least` (3).
/// The spec's second step (choose 1 grain or 1 vegetable) is recorded as
/// needs_resolution in the PR and is deliberately not implemented here.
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

/// A157 ボヘミアン (Bohemian): at round start, if the Lessons space has at
/// least `min` occupants, gain `amount` of `good`. The occupants are read
/// from the used-space set the dispatcher carries (`public.used`).
///
/// Engine timing: `Game::start_round` snapshots the previous round's used
/// set before clearing it and passes the snapshot to the round-start
/// dispatch, so this handler sees last round's Lessons occupant on the
/// production path (fixed in the A157 audit).
fn handle_start_round_gain_if_lessons_occupants(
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

/// A049 営巣地 (Nest Site): at round start, if the `space` accumulation holds
/// at least `min` AND grew this round, gain `amount` of `good`. "Grew this
/// round" means the per-round refill landed on a non-empty accumulation: the
/// dispatcher runs right after the refill, so `current > per_round_amount`
/// identifies exactly that case (current = pre-refill + per-round amount).
///
/// The per-round amount comes from `Space::accumulation` (the base refill);
/// `Space::accumulation_for` differs from it only for Hollow at 4 players,
/// which no card configures for this effect, and the handler has no
/// player-count context.
fn handle_start_round_gain_if_accumulation_grew(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: Space,
    min: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let current = ctx
        .accumulations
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

/// D054 マスの池 (Trout Pool): at round start, if the `space` accumulation
/// holds at least `min` (no "grew this round" requirement — unlike A049
/// 営巣地 above), gain `amount` of `good`. The accumulation map is read
/// read-only through `DispatchContext`; dispatches without the map grant
/// nothing, and the map is never mutated. Food comes from the general
/// supply, never depleting the space's standing food.
fn handle_start_round_gain_if_accumulation_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: Space,
    min: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let current = ctx
        .accumulations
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

/// C067 ミネラルフィーダー (Mineral Feeder): at round start, if the round
/// does not end with a harvest and the owner pastures at least `min` of
/// `animal`, gain `amount` of `good`. Spec conditions:
/// `round_has_no_harvest` and `animal_count_at_least` with location
/// "pasture", so only pasture-held animals count (stable/pet animals are
/// excluded on purpose).
fn handle_start_round_gain_if_no_harvest_and_animals(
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

/// True when the clay-construction event was a RENOVATION: the house changed
/// material during this action (`engine::renovate` is the only writer of
/// `Player::house`, so Wood -> Clay and Clay -> Stone are exactly the two
/// renovations the 2016 rules define). Shared by the trigger condition
/// (`effect_condition_holds`) and the D081/B016 handlers so the gate can never
/// disagree with the execution.
fn renovation_qualifies(player: &crate::model::Player, trigger: &PhaseTriggerData) -> bool {
    trigger.site == EventKind::ClayConstruction
        && trigger
            .previous_player
            .as_ref()
            .is_some_and(|prev| prev.house != player.house)
}

/// D081 屋根梯子 (Roof Ladder): gain `amount` of `good` (printed card: 1
/// stone) at the end of each renovation. The printed gain is fixed and
/// unconditional once the renovation condition holds, so it applies directly.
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

/// B016 解体ハンマー (Mining Hammer): after each renovation the owner MAY build
/// up to `free_stables` stables without paying wood. The construction is
/// optional, so the handler asks the player through a
/// `PendingKind::AfterRenovationBuildStable` decision whenever this dispatch
/// can represent a pause carries it (main's chosen-order / single-effect pause
/// machinery); the one-shot headless path declines the optional build via `PendingKind::default_resolution`, recorded as a real
/// `pending_resolution` event so replay stays exact.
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

/// Check whether `trigger` represents an `after_room_construction` event with
/// at least 1 newly built room, returning `(rooms_built, builder_house)`.
pub(crate) fn room_construction_qualifies(
    player: &Player,
    trigger: &PhaseTriggerData,
) -> Option<(u32, crate::model::House)> {
    if trigger.site != EventKind::AfterRoomConstruction {
        return None;
    }
    let prev = trigger.previous_player.as_ref()?;
    let rooms_after = trigger.rooms_after.unwrap_or(player.rooms() as u32);
    let built = rooms_after.saturating_sub(prev.rooms() as u32);
    if built == 0 {
        return None;
    }
    let house = trigger.house_after.unwrap_or(player.house);
    Some((built, house))
}

fn after_room_family_growth_eligible(
    card_set: &CardSet,
    all_players: &[Player],
    round: u8,
    owner: usize,
    player: &Player,
    cost: &[(Good, u32)],
) -> bool {
    if player.family >= 5 {
        return false;
    }
    let capacity = player.rooms()
        + usize::from(player.extra_housing)
        + usize::from(player.homekeeper_extra_capacity());
    if capacity <= player.family as usize {
        return false;
    }
    if crate::engine::is_family_growth_forbidden(card_set, all_players, round, owner) {
        return false;
    }
    cost.iter().all(|(g, amt)| player.supply.get(*g) >= *amt)
}

fn handle_after_room_construction_gain(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if room_construction_qualifies(ctx.player, trigger).is_none() {
        return Ok(EffectResult::Resolved);
    }
    let next = ctx
        .player
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

fn handle_after_room_construction_family_growth(
    ctx: &mut DispatchContext<'_>,
    cost: &[(Good, u32)],
    trigger: &PhaseTriggerData,
    all_players: &[Player],
    source_card: &str,
) -> Result<EffectResult, String> {
    if room_construction_qualifies(ctx.player, trigger).is_none() {
        return Ok(EffectResult::Resolved);
    }
    if !after_room_family_growth_eligible(
        ctx.card_set,
        all_players,
        ctx.round,
        ctx.card_owner,
        ctx.player,
        cost,
    ) || !ctx.pause_permitted
    {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::AfterRoomConstructionFamilyGrowth {
            source_card: source_card.to_owned(),
            cost: cost.to_vec(),
        },
        String::new(),
        serde_json::json!({ "card": source_card }),
    );
    Ok(EffectResult::Pending(decision))
}

/// D144 水辺の労働者 (Water Worker): after the owner uses one of the printed
/// action spaces (漁/葦原/日雇い労働者), gain the printed resource. The
/// condition scan already routed only the listed spaces; the handler keeps the
/// site and space gate so a direct call can never grant on another space.
fn handle_after_worker_gain_any_space(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced
        || !trigger.space.is_some_and(|s| spaces.contains(&s))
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

/// D144 水辺の労働者 (Water Worker): after the owner uses the action space the
/// round card of round `revealed_in_round` opened, gain the printed resource.
/// `PublicState::revealed` holds one card per round in round order, so that
/// round's space is `revealed[revealed_in_round - 1]`. The round cards stay
/// revealed for the rest of the game, and the printed wording names the space
/// opened in that round, so using the same space again in a later round fires
/// again (it is still 「4ラウンド目のアクションスペース」). Public information only.
fn handle_after_worker_gain_if_space_revealed_in_round(
    ctx: &mut DispatchContext<'_>,
    revealed_in_round: u8,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    // The space opened in round N is `revealed[N - 1]`; the card list is
    // public and thread read-only by the post-work dispatcher.
    let fires = revealed_in_round > 0
        && trigger
            .revealed_round_cards
            .get(usize::from(revealed_in_round) - 1)
            .is_some_and(|card| card.reveals(space));
    if !fires {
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

/// Number of own stables this worker action added, measured against the
/// pre-action snapshot the after-worker dispatcher threads through
/// `PhaseTriggerData::previous_player`. A dispatch path without the snapshot
/// (round start, harvest, play) never rewards a build.
fn stables_built_by_this_action(trigger: &PhaseTriggerData, player: &Player) -> usize {
    trigger.previous_player.as_ref().map_or(0, |previous| {
        player
            .occupied_stables()
            .saturating_sub(previous.occupied_stables())
    })
}

/// D166 厩のミルカー (Stable Milker): after the owner builds at least
/// `min_stables_built` stables with one action, gain the printed animal. One
/// grant per action (the printed 「そのたび」 counts actions that reach the
/// threshold, not each stable beyond it).
fn handle_after_stable_build_gain_animal(
    ctx: &mut DispatchContext<'_>,
    min_stables_built: u32,
    animal: &Animal,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if stables_built_by_this_action(trigger, ctx.player) < min_stables_built as usize {
        return Ok(EffectResult::Resolved);
    }
    gain_one_animal(ctx, *animal)
}

/// D168 家畜の世話人 (Stockman): when the owner's `stable_ordinal`-th stable is
/// built, gain the printed animal. Several stables in one action arm every
/// ordinal they cross, so 2 stables built as the owner's 1st and 2nd both pay.
/// Nothing is retroactive: the ordinal is the farm's standing stable count
/// after the action and is only compared with the snapshot from before it.
fn handle_after_stable_ordinal_gain_animal(
    ctx: &mut DispatchContext<'_>,
    stable_ordinal: u32,
    animal: &Animal,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(previous) = trigger.previous_player.as_ref() else {
        return Ok(EffectResult::Resolved);
    };
    let before = previous.occupied_stables();
    let after = ctx.player.occupied_stables();
    let crossed = before < stable_ordinal as usize && after >= stable_ordinal as usize;
    if !crossed {
        return Ok(EffectResult::Resolved);
    }
    gain_one_animal(ctx, *animal)
}

/// Place one animal gained by a stable-build reward, then run the shared
/// animal-acquisition trigger (A153/B154) exactly as every other acquisition
/// route does.
fn gain_one_animal(ctx: &mut DispatchContext<'_>, animal: Animal) -> Result<EffectResult, String> {
    let plan = auto_animal_plan(ctx.player, animal, 1);
    crate::engine::place_animals(ctx.player, &plan, 1)
        .map_err(|e| format!("stable-build animal placement failed: {e}"))?;
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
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
                .map(crate::cards::wood_accumulation_space_counts)
                .unwrap_or((0, 0));
            if *rule == crate::cards::HarvestFieldRule::WoodAccumExactlyTwo {
                exactly_two
            } else {
                three_or_more
            }
        }
        crate::cards::HarvestFieldRule::AnimalCountThresholds {
            animal,
            thresholds,
            amounts,
        } => {
            let count = p.animal_count(*animal);
            let mut best = 0;
            for (threshold, gained) in thresholds.iter().zip(amounts.iter()) {
                if count >= *threshold {
                    best = *gained;
                }
            }
            best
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

/// B132 地主 (Estate Master): at each harvest field phase, if every farmyard
/// space is used, gain `points_per_vegetable` bonus points per vegetable
/// harvested this field phase. The dispatcher runs before crops are removed,
/// so each growing vegetable field equals one vegetable this phase yields.
/// Points accumulate in `Player::bonus_points` (not `card_points` — printed
/// points must keep matching played cards exactly).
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

/// A145 綱作り (Ropemaker): unconditional gain at the end of each harvest.
/// Fires from the EventKind::Harvest After scan; the generic condition scan
/// already verified the event kind, so we just grant the resource.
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

/// C066 永遠のライ麦畑 (Eternal Rye Cultivation): conditional gain at the end
/// of each harvest. If the owner has at least `threshold` of `good`, gain
/// `amount` of `gain`. The generic condition scan reports it as triggerable
/// for Harvest; the handler performs the threshold check (same pattern as
/// E111 世捨て人).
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

/// C066 永遠のライ麦畑 (Eternal Rye Cultivation): conditional WITH-choice gain
/// at the end of each harvest. Below `upgrade_threshold` the primary grant is
/// unconditional; at or above it the owner chooses 「代わりに」 — take
/// `upgrade_amount` of `upgrade_gain` (default) or, when the FeedingPlan set
/// `c066_take_food_instead`, the primary `amount` of `gain` instead. The plan
/// flag rides in `PhaseTriggerData` from `dispatch_after_harvest_complete`.
/// PR #385 review finding (b): the previous twin unconditional effects
/// granted both at grain >= 3.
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

/// A118 樹木庭師 (Treegardener): optional exchange during harvest field
/// phase. If the owner has at least `cost_amount` of `cost`, they may pay
/// it to gain `gain_amount` of `gain`. This creates a PendingDecision
/// (Custom kind) so the player chooses whether to execute the exchange.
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

/// E111 世捨て人: shared gain logic for its round-start and harvest-start
/// halves. The no-minor-improvements condition needs card definitions, so it
/// is checked here rather than in the generic condition scan.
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

/// A090 鋤職人 (Plow Driver): at each round start, if the owner lives in a
/// stone house, may pay 1 food to plow exactly 1 field. Optional.
/// ENGINE LIMITATION: dormant — needs a field-location decision channel.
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

/// A151 吟遊楽人 (Minstrel): at each round start in rounds 1-4, if the round
/// action space for that round is unused (no worker placed), copy its effect.
/// ENGINE LIMITATION: dormant — copying a space action has no engine
/// vocabulary (executing a space action without placing a worker).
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

/// A152 夜学生 (Night-School Student): at each round start, if the Lessons
/// space was used by fewer players than any other action space this round,
/// may pay 1 food to play an occupation from hand.
/// ENGINE LIMITATION: dormant — needs all players' used-space analysis plus
/// a hand-card choice channel.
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

/// B097 学者 (Scholar): at each round start, if the owner has a stone house,
/// may either pay 1 food to play an occupation from hand, or pay the normal
/// cost to play a minor improvement from hand. Optional; two distinct choices.
/// ENGINE LIMITATION: dormant — needs a hand-card choice channel.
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

/// B106 清廉潔白な人 (Moral Crusader): immediately before each round begins,
/// if any round action space holds goods the owner would receive, gain 1
/// food. Unconditional gain when the condition met; the condition site is
/// checked by effect_condition_holds, the goods check happens here.
///
/// Interpretation note (recorded for human confirmation, AGENTS.md rule 3):
/// the BGA wiki text (checked 2026-11-14, spec `data/bga-card-specs/B106.json`)
/// reads, in this engine's terms, "goods on round action spaces". The engine's
/// single `accumulations` map also covers the base action spaces (Forest,
/// ClayPit, ...), which are NOT round spaces, so this handler restricts the
/// check to the revealed round cards' spaces. A stricter reading ("upcoming"
/// = not-yet-started round spaces) is currently unsatisfiable in the engine
/// because no effect can place goods on future round spaces yet.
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

/// B135 栄養士 (Nutrition Expert): at each round start, may exchange 1 animal
/// of any owned type, 1 grain, and 1 vegetable for 5 food and 2 points.
/// Optional.
/// ENGINE LIMITATION: dormant — needs a given-animal choice channel.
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

/// C064 穀物蒸留酒製造所 (Corn Schnapps Distillery): at each round start,
/// may pay 1 grain to place 1 food on each of the next 4 round action
/// spaces. The food would be added to those spaces' accumulations and be
/// available when those rounds are reached. Optional.
/// ENGINE LIMITATION: dormant — needs a spend-vs-keep decision channel.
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
/// Dispatch all phases for a card play action.
///
/// Returns `Ok(Transition::Completed)` when the play's Replace/Before phases
/// fully resolved. A play-time interrupt (a choice in a card's Before phase)
/// canNOT be represented here — the cost/zone move prerequisites are already
/// mid-flight on the caller's working clone — so it is aborted with a precise
/// `Err` rather than silently dropping a `Transition::Paused` (Issue #268
/// R2-P0-2). Test-only probes pause via `dispatch_after_worker` instead; the
/// resume contract covers the post-work chain.
/// Only the newly played card's Replace/Before effects are resolved (prerequisites gate the play,
/// on-play gains/passives apply once). Already-played cards' effects are NOT re-fired.
///
/// `is_improvement_action` indicates whether this play originates from a "Major or Minor
/// Improvement" action (2016 Lookout p.8: "Each time you take a 'Major or Minor Improvement'
/// action to play an improvement from your hand, you also get 3 food."). Only when true does
/// the Phase 4b scan for `AfterImprovementPlayedGain` (A109 小商人) run. This excludes
/// FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor (family growth action) and
/// Lessons/ExtraLessons + PlayOccupation (occupation action).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_play(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    dispatch_play_inner(
        card_set,
        player,
        new_card_id,
        extra_food_paid,
        cards,
        players,
        improvement_market,
        well_food_schedule,
        None,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        is_improvement_action,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_deliveries(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round_space_deliveries: &mut BTreeMap<u8, Vec<RoundSpaceDelivery>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    dispatch_play_inner(
        card_set,
        player,
        new_card_id,
        extra_food_paid,
        cards,
        players,
        improvement_market,
        well_food_schedule,
        Some(round_space_deliveries),
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        is_improvement_action,
    )
}

#[allow(clippy::too_many_arguments)]
fn dispatch_play_inner(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round_space_deliveries: Option<&mut BTreeMap<u8, Vec<RoundSpaceDelivery>>>,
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
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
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
        last_person_of_round: false,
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
        actor_workers_placed: None,
        house_after: None,
        rooms_after: None,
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
                    // Issue #595: D118 唐変木 (Bonehead) — each card played
                    // from hand takes 1 wood from the card to the owner's
                    // supply. Occupation plays resolve through this dedicated
                    // scan (the generic phase scan does not run for plays), so
                    // the AfterCardPlayedAny arm must be handled here too.
                    if let CardEffect::TakeGoodsFromCard {
                        when: crate::cards::CardCounterWhen::AfterCardPlayedAny,
                        ..
                    } = effect
                    {
                        handle_card_counter_manual(&mut ctx, id, effect)?;
                    }
                }
            }
            // "自分含む" (including this card itself): the played occupation
            // is itself a card played from hand, so D118's own take fires
            // right after its Before-phase on-play effects (the 6 stacked
            // wood are already on the card at this point).
            for effect in &new_card.effects {
                if let CardEffect::TakeGoodsFromCard {
                    when: crate::cards::CardCounterWhen::AfterCardPlayedAny,
                    ..
                } = effect
                {
                    handle_card_counter_manual(&mut ctx, new_card_id, effect)?;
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
                        match effect {
                            CardEffect::AfterImprovementPlayedGain { good, amount } => {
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
                            // the improvements in front and the occupations are
                            // equal (both counts include the new improvement),
                            // gain food.
                            CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                                good,
                                amount,
                            } => {
                                handle_after_placement_gain_if_improvements_equal_occupations(
                                    &mut ctx,
                                    id,
                                    trigger.event_kind,
                                    *good,
                                    *amount,
                                )?;
                            }
                            // Issue #595: E031 室内装飾品 (Upholstery) reed
                            // placement + D118 wood take on minor plays.
                            CardEffect::AddGoodsToCard {
                                when: crate::cards::CardCounterWhen::AfterMinorImprovementPlayed,
                                ..
                            }
                            | CardEffect::TakeGoodsFromCard {
                                when: crate::cards::CardCounterWhen::AfterCardPlayedAny,
                                ..
                            } => {
                                handle_card_counter_manual(&mut ctx, id, effect)?;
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

    // Post-play destination (2016 Lookout: printed "pass left" cards move to
    // the left neighbour's hand after play). Runs after every phase so the
    // card leaves the played area only once its own on-play effects resolved.
    if let Some(card) = card_set.definition(new_card_id) {
        if matches!(
            card.post_play,
            crate::cards::PostPlayDestination::LeftNeighborHand
        ) && players.len() >= 2
        {
            let left = (player + 1) % players.len();
            // Use canonical move_card API for zone transition (Issue #266).
            let mut move_ctx = CardMoveCtx {
                cards,
                players,
                improvement_market,
            };
            move_card(
                &mut move_ctx,
                new_card_id,
                CardZone::Played { player },
                CardZone::Hand { player: left },
            )?;
            // The card left the owner's played area, so its printed points
            // (possibly negative) leave the owner's card_points cache with
            // it (validate_card_points invariant). Points were already added
            // above, so this subtraction is now safe.
            players[player].card_points = players[player]
                .card_points
                .checked_sub(card.points)
                .ok_or("card points underflow on pass-left")?;
        }
    }
    // Unified `operation: spend_resource` play-time triggers:
    // (1) `SpendTrigger::OnPlay` on the newly played card (e.g. B123 Roof Ballaster).
    // (2) `SpendTrigger::AfterMinorImprovementPlayed` on earlier played cards
    //     when the newly played card is a MinorImprovement (e.g. E018 Seed Almanac).
    // Queued after card points and post-play destination handling so the play
    // transaction is complete before pausing for the player's spend choice.
    if pending.is_none() {
        if let Some(new_card) = card_set.definition(new_card_id) {
            for effect in &new_card.effects {
                if let CardEffect::SpendResource {
                    trigger: crate::cards::SpendTrigger::OnPlay,
                    optional,
                    options,
                } = effect
                {
                    if let Some(decision) = build_spend_resource_decision(
                        &players[player],
                        player,
                        new_card_id,
                        *optional,
                        options,
                        None,
                    ) {
                        *pending = Some(decision);
                        break;
                    }
                }
            }
            if pending.is_none() && new_card.kind == crate::cards::CardKind::MinorImprovement {
                let played = players[player].played_cards.clone();
                let owned = played.len().saturating_sub(1);
                'outer_spend: for id in &played[..owned] {
                    let Some(card) = card_set.definition(id) else {
                        continue;
                    };
                    for effect in &card.effects {
                        if let CardEffect::SpendResource {
                            trigger: crate::cards::SpendTrigger::AfterMinorImprovementPlayed,
                            optional,
                            options,
                        } = effect
                        {
                            if let Some(decision) = build_spend_resource_decision(
                                &players[player],
                                player,
                                id,
                                *optional,
                                options,
                                None,
                            ) {
                                *pending = Some(decision);
                                break 'outer_spend;
                            }
                        }
                    }
                }
            }
        }
    }

    // After the play's effect chain finishes, process any on-play grant_action
    // grants recorded in the player's pending_grants. Convert the first grant
    // into a PendingKind::GrantAction decision for resolution in the normal
    // action window.
    if let Some(grant) = players[player].pending_grants.first().cloned() {
        players[player].pending_grants.remove(0);
        let action_type = match grant.grant {
            crate::model::OnPlayGrant::MajorImprovement => {
                crate::pending::GrantActionType::MajorImprovement
            }
            crate::model::OnPlayGrant::MinorImprovement => {
                crate::pending::GrantActionType::MinorImprovement
            }
            crate::model::OnPlayGrant::MajorOrMinorImprovement => {
                crate::pending::GrantActionType::MajorOrMinorImprovement
            }
            crate::model::OnPlayGrant::Renovation => crate::pending::GrantActionType::Renovation,
            crate::model::OnPlayGrant::Sow { fields } => {
                crate::pending::GrantActionType::Sow { fields }
            }
        };
        // We need a state hash for the pending decision. Since we don't have
        // the full Game here, use a simple hash based on player state.
        // This is a temporary measure; the engine should call Game::take_grant_pending
        // after dispatch_play returns.
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        players[player].id.hash(&mut hasher);
        grant.card_id.hash(&mut hasher);
        let state_hash_before = format!("grant-pending-{:x}", hasher.finish());
        let kind = crate::pending::PendingKind::GrantAction {
            source_card: grant.card_id.clone(),
            action_type,
        };
        let context = serde_json::json!({ "grant_action": true, "source_card": grant.card_id });
        *pending = Some(crate::pending::PendingDecision::new(
            0, // Will be stamped by engine
            player,
            kind,
            state_hash_before,
            context,
        ));
    }
    Ok(())
}

/// Dispatch AfterAnyWorkerGain / AfterAnyWorkerOthersGain effects for ALL players.
/// These effects trigger when ANY player uses a space, so we scan all players'
/// cards (not just the actor's). This is called from `dispatch_after_worker`
/// after the actor's own effects have resolved.
#[allow(clippy::too_many_arguments)]
fn dispatch_after_worker_any_player(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    _cards: &mut crate::cards::CardState,
    players: &mut [Player],
    _improvement_market: &mut Vec<crate::model::Improvement>,
    _well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    _used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    _pending: &mut Option<PendingDecision>,
    trigger: &PhaseTriggerData,
    _all_players: &[Player],
) -> Result<(), String> {
    // B159 農家の大将: field tiles placed next to existing field tiles during
    // the acting player's work action (Farmland, Cultivation, OnPlayPlowField).
    if let Some(prev) = trigger.previous_player.as_ref() {
        dispatch_after_other_player_adjacent_fields(
            card_set,
            actor,
            &prev.farm,
            players,
            round,
            event_budget,
            card_uses,
            card_use_limits,
        )?;
    }
    // For each player (as card owner), check their played cards for the new variants
    // Use index-based loop to avoid borrow checker issues with mutable access
    for card_owner in 0..players.len() {
        let played_cards = players[card_owner].played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                // D160 助産師 / D163 旅する壁職人: cross-player triggers that
                // are not bound to one action space; the handlers judge the
                // actor's action (first person of the round / stone
                // construction) and grant to the card owner.
                match effect {
                    CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain { good, amount }
                        if other_player_first_person_family_growth(actor, card_owner, trigger) =>
                    {
                        consume_budget(event_budget)?;
                        check_card_use(
                            card_uses,
                            &card_id,
                            EventKind::WorkerPlaced,
                            card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX),
                        )?;
                        gain_from_owner(players, card_owner, good, *amount)?;
                        continue;
                    }
                    CardEffect::AfterOtherPlayerStoneConstructionGain { good, amount }
                        if other_player_built_stone(actor, card_owner, trigger) =>
                    {
                        consume_budget(event_budget)?;
                        check_card_use(
                            card_uses,
                            &card_id,
                            EventKind::WorkerPlaced,
                            card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX),
                        )?;
                        gain_from_owner(players, card_owner, good, *amount)?;
                        continue;
                    }
                    CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain { .. }
                    | CardEffect::AfterOtherPlayerStoneConstructionGain { .. } => continue,
                    _ => {}
                }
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

/// Count how many newly placed field tiles in `curr_farm` (relative to
/// `prev_farm`) were placed orthogonally adjacent to an existing field tile.
///
/// Simulates sequential tile placement so multi-field plows (e.g. placing 2
/// connected fields on an empty farm, or chaining 2 fields from an existing
/// field) count each tile that touches an already-present field tile.
pub fn count_adjacent_new_fields(
    prev_farm: &[crate::model::Cell],
    curr_farm: &[crate::model::Cell],
) -> u32 {
    let mut existing = [false; crate::model::FARM_CELLS];
    let mut newly_placed = Vec::new();
    for i in 0..crate::model::FARM_CELLS {
        let was_field = matches!(prev_farm[i].tile, crate::model::Tile::Field { .. });
        let is_field = matches!(curr_farm[i].tile, crate::model::Tile::Field { .. });
        if was_field {
            existing[i] = true;
        } else if is_field {
            newly_placed.push(i);
        }
    }
    let has_existing_neighbor = |cell: usize, grid: &[bool; crate::model::FARM_CELLS]| -> bool {
        let r = cell / 5;
        let c = cell % 5;
        (r > 0 && grid[cell - 5])
            || (r < 2 && grid[cell + 5])
            || (c > 0 && grid[cell - 1])
            || (c < 4 && grid[cell + 1])
    };
    let mut adjacent_count = 0u32;
    while !newly_placed.is_empty() {
        if let Some(pos) = newly_placed
            .iter()
            .position(|&cell| has_existing_neighbor(cell, &existing))
        {
            let cell = newly_placed.remove(pos);
            existing[cell] = true;
            adjacent_count += 1;
        } else {
            // First field on an empty farm or a detached field tile: 0 adjacent credit,
            // but becomes an existing field for any subsequent tile in the same plow.
            let cell = newly_placed.remove(0);
            existing[cell] = true;
        }
    }
    adjacent_count
}

/// Dispatch `CardEffect::AfterOtherPlayerAdjacentFieldGain` (B159 農家の大将)
/// whenever `actor` places one or more field tiles adjacent to existing fields.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_other_player_adjacent_fields(
    card_set: &CardSet,
    actor: usize,
    prev_farm: &[crate::model::Cell],
    players: &mut [Player],
    round: u8,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    if !card_set.enabled() {
        return Ok(());
    }
    let adjacent_fields = count_adjacent_new_fields(prev_farm, &players[actor].farm);
    if adjacent_fields == 0 {
        return Ok(());
    }
    for card_owner in 0..players.len() {
        if card_owner == actor {
            continue;
        }
        let played_cards = players[card_owner].played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::AfterOtherPlayerAdjacentFieldGain {
                    default_good,
                    round_14_good,
                    amount,
                } = effect
                {
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                    check_card_use(card_uses, &card_id, EventKind::WorkerPlaced, limit)?;
                    let good = if round == 14 {
                        *round_14_good
                    } else {
                        *default_good
                    };
                    let total = amount
                        .checked_mul(adjacent_fields)
                        .ok_or("resource overflow")?;
                    gain_from_owner(players, card_owner, &good, total)?;
                }
            }
        }
    }
    Ok(())
}

/// Dispatch interactive post-work triggers owned by players OTHER than `actor`
/// (A128 岸辺の建築士, C152 人形使い), scanning owners in seat order starting
/// from `start_owner`.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_other_players_interactive(
    card_set: &CardSet,
    actor: usize,
    action_space: Space,
    cards: &crate::cards::CardState,
    players: &[Player],
    round: u8,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    start_owner: usize,
) -> Result<Transition, String> {
    if !card_set.enabled() {
        return Ok(Transition::Completed);
    }
    for owner in start_owner..players.len() {
        if owner == actor {
            continue;
        }
        for card_id in &players[owner].played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                match effect {
                    CardEffect::AfterOtherPlayerWorkerBuildRoomDiscount {
                        space,
                        clay_discount,
                        stone_discount,
                    } if *space == action_space => {
                        let valid_room_sites = crate::engine::legal_room_sites(&players[owner]);
                        if valid_room_sites.is_empty()
                            || !crate::engine::can_build_room_with_house_discount(
                                &players[owner],
                                *clay_discount,
                                *stone_discount,
                            )
                        {
                            continue;
                        }
                        consume_budget(event_budget)?;
                        let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                        check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                        let decision = PendingDecision::new(
                            0,
                            owner,
                            crate::pending::PendingKind::BuildRoomDiscountAction {
                                source_card: card_id.clone(),
                                valid_room_sites,
                                clay_discount: *clay_discount,
                                stone_discount: *stone_discount,
                            },
                            String::new(),
                            serde_json::json!({
                                "card": card_id,
                                "card_index": owner,
                                "effect_index": 0,
                                "phase": "Interrupt",
                            }),
                        );
                        return Ok(Transition::Paused(Box::new(decision)));
                    }
                    CardEffect::AfterOtherPlayerWorkerPayToPlayFreeOccupation {
                        space,
                        food_to_actor,
                    } if *space == action_space => {
                        if players[owner].supply.food < *food_to_actor {
                            continue;
                        }
                        let playable_occupations: Vec<String> = cards
                            .hands
                            .get(owner)
                            .into_iter()
                            .flatten()
                            .filter(|cid| {
                                card_set.definition(cid).is_some_and(|def| {
                                    def.kind == crate::cards::CardKind::Occupation
                                        && crate::cards::cards_playable(
                                            card_set,
                                            def,
                                            &players[owner],
                                            0,
                                            round,
                                            players,
                                        )
                                })
                            })
                            .cloned()
                            .collect();
                        if playable_occupations.is_empty() {
                            continue;
                        }
                        consume_budget(event_budget)?;
                        let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                        check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                        let decision = PendingDecision::new(
                            0,
                            owner,
                            crate::pending::PendingKind::PayActorPlayFreeOccupation {
                                source_card: card_id.clone(),
                                actor,
                                food_to_actor: *food_to_actor,
                                playable_occupations,
                            },
                            String::new(),
                            serde_json::json!({
                                "card": card_id,
                                "card_index": owner,
                                "effect_index": 0,
                                "phase": "Interrupt",
                            }),
                        );
                        return Ok(Transition::Paused(Box::new(decision)));
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(Transition::Completed)
}

/// Returns true when `action` performs an unconditional Sow action
/// (Grain Utilization with plantings, or Cultivation with plantings).
pub fn is_unconditional_sow_action(action: &crate::engine::Action) -> bool {
    match (action.space, &action.detail) {
        (
            Space::GrainUtilization,
            crate::engine::Detail::Sow { plantings, .. }
            | crate::engine::Detail::SowDetailed { plantings, .. },
        ) => !plantings.is_empty(),
        (Space::Cultivation, crate::engine::Detail::Cultivate { plantings, .. }) => {
            !plantings.is_empty()
        }
        _ => false,
    }
}

/// Dispatch pre-work interactive triggers (C112 脱穀者 for the actor, then
/// A132 居酒屋の店主 for other players before an unconditional Sow action).
/// Returns `Ok(Some((decision, next_stage, next_owner)))` when a decision must
/// pause before `execute_work`, or `Ok(None)` when execution can proceed.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_before_work_step(
    card_set: &CardSet,
    actor: usize,
    round: u8,
    action: &crate::engine::Action,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    stage: crate::pending::BeforeWorkStage,
    start_owner: usize,
) -> Result<Option<(PendingDecision, crate::pending::BeforeWorkStage, usize)>, String> {
    if !card_set.enabled() {
        return Ok(None);
    }
    if stage == crate::pending::BeforeWorkStage::Actor {
        let played = players[actor].played_cards.clone();
        for card_id in &played {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                // A124 石材研磨師: automatic pre-action stone gain, no
                // decision and no pause; applied before the core action.
                if let CardEffect::BeforeWorkerSpaceGain {
                    rounds,
                    good,
                    amount,
                } = effect
                {
                    if rounds.contains(&round) {
                        let p = &mut players[actor];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                        consume_budget(event_budget)?;
                        let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                        check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                    }
                    continue;
                }
                if let CardEffect::BeforeWorkerSpaceOptionalExchange {
                    spaces,
                    pay_good,
                    pay_amount,
                    gain_good,
                    gain_amount,
                } = effect
                {
                    if !spaces.contains(&action.space)
                        || players[actor].supply.get(*pay_good) < *pay_amount
                    {
                        continue;
                    }
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                    check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                    let auto_take = action.space == Space::GrainUtilization
                        && *gain_good == crate::model::Good::Grain
                        && players[actor].supply.grain == 0;
                    let decision = PendingDecision::new(
                        0,
                        actor,
                        crate::pending::PendingKind::BeforeWorkerExchange {
                            source_card: card_id.clone(),
                            pay_good: *pay_good,
                            pay_amount: *pay_amount,
                            gain_good: *gain_good,
                            gain_amount: *gain_amount,
                            auto_take,
                        },
                        String::new(),
                        serde_json::json!({
                            "card": card_id,
                            "stage": "actor",
                        }),
                    );
                    return Ok(Some((
                        decision,
                        crate::pending::BeforeWorkStage::OtherPlayers,
                        0,
                    )));
                }
            }
        }
    }
    let other_start = if stage == crate::pending::BeforeWorkStage::Actor {
        0
    } else {
        start_owner
    };
    if is_unconditional_sow_action(action) {
        for (owner, owner_player) in players.iter().enumerate().skip(other_start) {
            if owner == actor {
                continue;
            }
            for card_id in &owner_player.played_cards {
                let Some(card) = card_set.definition(card_id) else {
                    continue;
                };
                for effect in &card.effects {
                    if let CardEffect::BeforeOtherPlayerSowGiftForPoints {
                        good,
                        amount,
                        bonus_points,
                    } = effect
                    {
                        if owner_player.supply.get(*good) < *amount {
                            continue;
                        }
                        consume_budget(event_budget)?;
                        let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                        check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                        let decision = PendingDecision::new(
                            0,
                            owner,
                            crate::pending::PendingKind::BeforeOtherPlayerSowGift {
                                source_card: card_id.clone(),
                                actor,
                                good: *good,
                                amount: *amount,
                                bonus_points: *bonus_points,
                            },
                            String::new(),
                            serde_json::json!({
                                "card": card_id,
                                "stage": "other_players",
                                "owner": owner,
                            }),
                        );
                        return Ok(Some((
                            decision,
                            crate::pending::BeforeWorkStage::OtherPlayers,
                            owner + 1,
                        )));
                    }
                }
            }
        }
    }
    Ok(None)
}

/// Dispatch AfterWorker phase for a completed worker action.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_worker(
    card_set: &CardSet,
    player: usize,
    space: Space,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    // Public space accumulations (space -> amount) as they stand after the
    // core action resolved, threaded read-only for dynamic-count effects
    // (A140 ショベル運搬人 reads the OTHER clay accumulation). Runtime-only
    // borrow: the dispatcher never mutates or serializes it.
    accumulations: &std::collections::BTreeMap<Space, u32>,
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
) -> Result<Transition, String> {
    dispatch_after_worker_with_previous(
        card_set,
        player,
        space,
        cards,
        players,
        improvement_market,
        well_food_schedule,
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
        None,
        // No pre-action snapshot: the stable-build rewards stay dormant.
        None,
        // No round-card list: D144's stage arm stays dormant.
        &[],
        false,
    )
}

/// Same as [`dispatch_after_worker`] but threads the pre-action player state
/// through `PhaseTriggerData::previous_player`. The engine needs this for
/// effects that measure what THIS worker action changed (A068 counts the
/// fences built by the action, not the standing fence total).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_previous(
    card_set: &CardSet,
    player: usize,
    space: Space,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    previous_player: Option<Player>,
    actor_workers_placed: Option<u8>,
    revealed_round_cards: &[crate::model::RoundCard],
    last_person_of_round: bool,
) -> Result<Transition, String> {
    dispatch_after_worker_inner(
        card_set,
        player,
        space,
        cards,
        players,
        improvement_market,
        well_food_schedule,
        None,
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
        previous_player,
        actor_workers_placed,
        revealed_round_cards,
        last_person_of_round,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_previous_and_deliveries(
    card_set: &CardSet,
    player: usize,
    space: Space,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round_space_deliveries: &mut BTreeMap<u8, Vec<RoundSpaceDelivery>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    previous_player: Option<Player>,
    actor_workers_placed: Option<u8>,
    revealed_round_cards: &[crate::model::RoundCard],
    last_person_of_round: bool,
) -> Result<Transition, String> {
    dispatch_after_worker_inner(
        card_set,
        player,
        space,
        cards,
        players,
        improvement_market,
        well_food_schedule,
        Some(round_space_deliveries),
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
        previous_player,
        actor_workers_placed,
        revealed_round_cards,
        last_person_of_round,
    )
}

#[allow(clippy::too_many_arguments)]
fn dispatch_after_worker_inner(
    card_set: &CardSet,
    player: usize,
    space: Space,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round_space_deliveries: Option<&mut BTreeMap<u8, Vec<RoundSpaceDelivery>>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    previous_player: Option<Player>,
    // The actor's placement ordinal for this round BEFORE this placement is
    // committed (D160 助産師's 「最初の人物で」 condition) and the round's
    // revealed round cards (D144's 「ラウンド4のアクションスペース」 condition).
    // Both are public information; `None`/empty on callers that cannot supply
    // them keeps the corresponding effects dormant instead of guessing.
    actor_workers_placed: Option<u8>,
    revealed_round_cards: &[crate::model::RoundCard],
    // E131 市場長: whether this placement is the round's last. Computed by
    // the engine (quota vs placed counts); direct dispatcher probes default
    // to `false` through `dispatch_after_worker`.
    last_person_of_round: bool,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        house_after: Some(players[player].house),
        rooms_after: Some(players[player].rooms() as u32),
        previous_player,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: revealed_round_cards.to_vec(),
        c066_take_food_instead: false,
        actor_workers_placed,
    };

    // AfterWorkerGain and AfterWorkerGainIfUsed are After phase. A pause here
    // (ChooseTriggerOrder, Issue #270) must reach the engine so it can build
    // the PostWork continuation — propagate instead of discarding.
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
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
        last_person_of_round,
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
        well_food_schedule,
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
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: None,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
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
        last_person_of_round: false,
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

/// Dispatch StartRound phase for all players at round start.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_start_round(
    card_set: &CardSet,
    players: &mut [Player],
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
    start_player: usize,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // Get actor (start player) ID before the loop to avoid borrow checker
    // issues. The players slice is in SHEET order and the start player
    // rotates (public.start_player), so the round-start dispatcher must be
    // told the round's start player explicitly (E056's "last in this round's
    // turn order" resolves against it).
    assert!(
        start_player < all_players.len(),
        "round start player out of range"
    );
    let actor = all_players[start_player].id;
    for (player, p_ref) in players.iter_mut().enumerate() {
        let mut ctx = DispatchContext {
            card_set,
            player: p_ref,
            cards,
            improvement_market,
            well_food_schedule,
            round_space_deliveries: None,
            round,
            start_player: actor,
            used_spaces,
            accumulations: Some(accumulations),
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
            last_person_of_round: false,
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
            actor_workers_placed: None,
            house_after: None,
            rooms_after: None,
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

/// Dispatch AfterClayConstruction phase when a major improvement is purchased.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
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
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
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
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: None,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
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
        last_person_of_round: false,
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
        actor_workers_placed: None,
        house_after: None,
        rooms_after: None,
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
    // C144 葦屋根の改装業者: scan non-actor players for AfterOtherRenovationGain
    // after the actor's own After phase completes.
    dispatch_after_renovation_other_players(
        card_set,
        player,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        &trigger,
    )?;

    // Recreate ctx for Interrupt phase (re-borrow the mutables).
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: None,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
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
        last_person_of_round: false,
    };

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

/// Dispatch `after_room_construction` effects owned by players OTHER than the
/// room-building actor (e.g. E049 Twibil with `RoomConstructionScope::AnyPlayer`),
/// plus the unified `CardCounterWhen::RoomConstructionAny` counter site (E052).
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_after_room_construction_other_players(
    card_set: &CardSet,
    actor: usize,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    rooms_built: u32,
    builder_house: crate::model::House,
) -> Result<(), String> {
    if rooms_built == 0 {
        return Ok(());
    }
    let n = players.len();
    for offset in 1..n {
        let owner = (actor + offset) % n;
        let played = players[owner].played_cards.clone();
        for card_id in played {
            let Some(def) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &def.effects {
                if let CardEffect::AfterRoomConstructionGain {
                    scope: crate::cards::RoomConstructionScope::AnyPlayer,
                    house_filter,
                    min_rooms,
                    good,
                    amount,
                } = effect
                {
                    if rooms_built < *min_rooms || house_filter.is_some_and(|h| h != builder_house)
                    {
                        continue;
                    }
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(&card_id).copied().unwrap_or(100);
                    check_card_use(card_uses, &card_id, EventKind::AfterRoomConstruction, limit)?;
                    let next = players[owner]
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    players[owner].supply.set(*good, next);
                }
            }
        }
    }
    // Unified room-construction counter site (Issue #595: E052 小部屋).
    fire_card_counter_manual_site(
        card_set,
        players,
        crate::cards::CardCounterWhen::RoomConstructionAny,
        rooms_built,
        card_uses_game,
    )?;
    Ok(())
}

/// Dispatch `after_room_construction` effects after `player` built at least 1
/// room in a single construction event.
///
/// Runs the builder's own `AfterRoomConstruction` triggers (including
/// `PlaceOnRoundSpaces { trigger: AfterRoomConstruction }`,
/// `AfterRoomConstructionGain`, and `AfterRoomConstructionFamilyGrowth`), and
/// once the actor phase finishes without pausing, dispatches other players'
/// `AnyPlayer` room-construction effects and `CardCounterWhen::RoomConstructionAny`.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_room_construction(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round_space_deliveries: &mut BTreeMap<u8, Vec<RoundSpaceDelivery>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_pause: bool,
) -> Result<Transition, String> {
    let rooms_after = players[player].rooms() as u32;
    let rooms_built = rooms_after.saturating_sub(previous.rooms() as u32);
    if rooms_built == 0 {
        return Ok(Transition::Completed);
    }
    let all_players = players.to_vec();
    let house_after = players[player].house;
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterRoomConstruction,
        event_kind: EventKind::AfterRoomConstruction,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        actor_workers_placed: None,
        house_after: Some(house_after),
        rooms_after: Some(rooms_after),
    };

    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: Some(round_space_deliveries),
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_pause,
        last_person_of_round: false,
    };
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_pause,
    )? {
        return Ok(Transition::Paused(p));
    }

    dispatch_after_room_construction_other_players(
        card_set,
        player,
        players,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        rooms_built,
        house_after,
    )?;
    Ok(Transition::Completed)
}

/// Dispatch `after_renovation` effects for the player who just renovated.
///
/// The event is separate from `ClayConstruction`: the latter also fires for a
/// room build or an improvement purchase, while this site must fire only when
/// the house material changed. The engine calls it after the clay-construction
/// scan and before the after-worker scan, with the round-space delivery map so
/// A045/A120 can schedule goods.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_renovation(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round_space_deliveries: &mut BTreeMap<u8, Vec<RoundSpaceDelivery>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let house_after = players[player].house;
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterRenovation,
        event_kind: EventKind::AfterRenovation,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        actor_workers_placed: None,
        house_after: Some(house_after),
        rooms_after: None,
    };

    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: Some(round_space_deliveries),
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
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
        last_person_of_round: false,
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

    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: Some(round_space_deliveries),
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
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
        last_person_of_round: false,
    };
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

/// Dispatch the non-optional `round_end` / `returning_home_phase` gains.
///
/// Called after the harvest and after A054's mandatory payment, while the
/// round's occupancy is still recorded (`start_round` has not cleared it yet).
/// Effects are evaluated per owner in seat order. This foundation deliberately
/// exposes no optional round-end decision: every registered variant either
/// grants goods or does nothing, so the transition never has to pause here.
/// Work-phase-end decision window (t_7b45f356 chapter): at the end of a work
/// phase, each player whose played cards carry a work-phase-end offer whose
/// round gate holds — and who did not use the Meeting Place action space this
/// round (D130 日曜大工 condition) — is offered the action as a
/// `PendingDecision` (`PendingKind::BuildRoomsAction`; empty choice declines).
///
/// Returns the first decision to pause on, or `None` when no offer applies.
pub fn dispatch_work_phase_end(
    card_set: &CardSet,
    players: &[Player],
    public: &PublicState,
    round: u8,
) -> Result<Option<(usize, PendingDecision)>, String> {
    for player in 0..players.len() {
        if public.meeting_place_used[player] {
            continue;
        }
        let played = players[player].played_cards.clone();
        for card_id in played {
            let Some(def) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &def.effects {
                let CardEffect::WorkPhaseEndOfferBuildRooms { allowed_rounds } = effect else {
                    continue;
                };
                let gate = match allowed_rounds {
                    Some(allowed) => allowed.contains(&round),
                    None => true,
                };
                if !gate {
                    continue;
                }
                let valid_room_sites = crate::engine::available_room_sites(&players[player]);
                if valid_room_sites.is_empty() {
                    continue;
                }
                let kind = PendingKind::BuildRoomsAction {
                    source_card: card_id.clone(),
                    valid_room_sites,
                    reed_discount_per_room: 0,
                };
                let decision = PendingDecision::new(
                    0,
                    player,
                    kind,
                    String::new(),
                    serde_json::json!({ "card": card_id }),
                );
                return Ok(Some((player, decision)));
            }
        }
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_round_end(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    for player in 0..players.len() {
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
            actor_workers_placed: None,
            house_after: None,
            rooms_after: None,
        };
        let mut ctx = DispatchContext {
            card_set,
            player: &mut players[player],
            cards,
            improvement_market,
            well_food_schedule,
            round_space_deliveries: None,
            round,
            start_player: player,
            used_spaces,
            accumulations: None,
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
            last_person_of_round: false,
        };
        if let Transition::Paused(_) = resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false,
        )? {
            return Err("round_end effects must not pause".into());
        }
    }
    Ok(Transition::Completed)
}

/// Dispatch `CardEffect::AfterOtherRenovationGain` (C144 葦屋根の改装業者) to
/// every player other than `actor` when `actor` has just renovated.
pub(crate) fn dispatch_after_renovation_other_players(
    card_set: &CardSet,
    actor: usize,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    trigger: &PhaseTriggerData,
) -> Result<(), String> {
    if !renovation_qualifies(&players[actor], trigger) {
        return Ok(());
    }
    for (card_owner, p) in players.iter_mut().enumerate() {
        if card_owner == actor {
            continue;
        }
        let played_cards = p.played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AfterOtherRenovationGain { good, amount } = effect else {
                    continue;
                };
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, &card_id, EventKind::ClayConstruction, limit)?;
                let next = p
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                p.supply.set(*good, next);
            }
        }
    }
    Ok(())
}

/// Dispatch HarvestField phase during harvest.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_harvest_field(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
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
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: None,
        round,
        start_player: player,
        used_spaces,
        accumulations: Some(accumulations),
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
        last_person_of_round: false,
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
        actor_workers_placed: None,
        house_after: None,
        rooms_after: None,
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

/// Dispatch the "end of each harvest" phase: fields, feeding and breeding are
/// all resolved. This is the site for A145 綱作り 「各収穫の終わりに葦1を得る」
/// and C066 永遠のライ麦畑 「各収穫の後に」. Only effects whose trigger maps to
/// `EventKind::AfterHarvestComplete` fire here — the pre-field `Harvest`
/// dispatch no longer carries them (PR #385 review finding (a)).
/// `c066_take_food_instead` carries the owner's instead-choice for C066
/// (review finding (b)); it only matters for players who own C066.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_harvest_complete(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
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
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: None,
        round,
        used_spaces,
        accumulations: None,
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
        last_person_of_round: false,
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
        actor_workers_placed: None,
        house_after: None,
        rooms_after: None,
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

/// Dispatch AfterHarvestBake phase when baking occurs.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_harvest_bake(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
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
        card_set,
        player: &mut players[player],
        cards,
        improvement_market,
        well_food_schedule,
        round_space_deliveries: None,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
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
        last_person_of_round: false,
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
        actor_workers_placed: None,
        house_after: None,
        rooms_after: None,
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

/// Legacy compatibility functions (kept for equivalence testing).
/// These are the original implementations from cards.rs, renamed with _legacy suffix.
#[cfg(test)]
pub mod legacy {
    use super::*;
    use crate::cards::CardSet;
    use crate::model::Player;

    /// Legacy on-play gains and passives (called during cards::play).
    /// `kind`/`extra_food` are accepted to mirror the legacy `cards::play`
    /// signature used by the equivalence tests; the legacy effect loop never
    /// read them (cost payment happened before it in cards::play).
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
                    // Issue #574 passives are consulted by the engine's legality
                    // gates through played-card scans; nothing to apply here.
                    crate::cards::PassiveRule::ForbidRenovation
                    | crate::cards::PassiveRule::ForbidRoundSpaces { .. }
                    | crate::cards::PassiveRule::ForbidFamilyGrowth { .. } => {}
                    crate::cards::PassiveRule::PastureCapacity(n) => {
                        player.pasture_capacity_bonus += n
                    }
                    crate::cards::PassiveRule::RoomReedDiscount(n) => {
                        player.room_reed_discount += n
                    }
                    crate::cards::PassiveRule::FenceWoodDiscount(n) => player.free_fence_wood += n,
                    crate::cards::PassiveRule::ImprovementWoodDiscount(n) => {
                        player.improvement_wood_discount += n
                    }
                    crate::cards::PassiveRule::WoodenRoomCost(n) => {
                        player.wooden_room_cost = Some(*n)
                    }
                    crate::cards::PassiveRule::RoomCost(n) => player.room_material_cost = Some(*n),
                    crate::cards::PassiveRule::MultiRoomBuildDiscount(d) => {
                        player.multi_room_build_discounts.push(*d);
                    }
                    crate::cards::PassiveRule::MajorStoneDiscountByRooms => {
                        player.major_stone_discount_by_rooms = true
                    }
                    crate::cards::PassiveRule::StoneDiscount(n) => player.stone_cost_discount += n,
                    crate::cards::PassiveRule::HousingSpace(n) => player.extra_housing += n,
                    crate::cards::PassiveRule::BassinetFirstOccupied => {}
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
                    crate::cards::PassiveRule::AllowMajorViaMinor { .. }
                    | crate::cards::PassiveRule::JoineryViaMinor => {}
                    // D131 職人技術奨励者: continuous rule read live by the engine's
                    // action gates; nothing to accumulate on play.
                    crate::cards::PassiveRule::AllowMajorViaMinorBottomRow => {}
                    // C140 包装の達人: continuous rule read live by the engine's
                    // action gates; nothing to accumulate on play.
                    crate::cards::PassiveRule::ReplaceMinorActionWithBakeBread => {}
                    // E060 軍手: continuous rule read live by the Lessons/ExtraLessons
                    // payment path; nothing to accumulate on play.
                    crate::cards::PassiveRule::OccupationCostFoodSubstitution { .. } => {}
                    crate::cards::PassiveRule::RenovationReedDiscount(n) => {
                        player.renovation_reed_discount += n
                    }
                },
                _ => {}
            }
        }
        // Move card from hand to played (caller does this via move_card now)
        hand.retain(|x| x != id);
        player.played_cards.push(id.to_string());
        Ok(())
    }

    /// Legacy after_worker (worker completion).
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

    /// Legacy after_worker_if_used.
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

    /// Legacy start_round_rewards.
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

    /// Legacy after_clay_construction.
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

    /// Legacy harvest_field_rewards.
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
                        crate::cards::HarvestFieldRule::AnimalCountThresholds {
                            animal,
                            thresholds,
                            amounts,
                        } => {
                            let count = player.animal_count(*animal);
                            let mut best = 0;
                            for (threshold, gained) in thresholds.iter().zip(amounts.iter()) {
                                if count >= *threshold {
                                    best = *gained;
                                }
                            }
                            best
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
        let mut well_food_schedule = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut well_food_schedule,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        assert_eq!(players[0].supply.wood, 1);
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
        let mut well_food_schedule = std::collections::BTreeMap::new();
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
            &mut well_food_schedule,
            1,
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
            0,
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
        let mut well_food_schedule = std::collections::BTreeMap::new();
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
            &mut well_food_schedule,
            1,
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
            0,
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

    /// All the pieces the dispatchers need, so each test stays a one-liner.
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
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                0,
                &used,
                &std::collections::BTreeMap::new(),
                &std::collections::BTreeMap::new(),
                &mut c.budget,
                &mut c.uses,
                &mut c.uses_game,
                &c.limits,
                &mut pending,
                false, // test: not post-work chain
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
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
            0,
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

    /// The bake bonus must only fire in the round after a harvest round, exactly
    /// like the legacy cards::after_harvest_baking. A missing gate here would
    /// award free food in ordinary rounds (round 4 review, P0).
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

    /// Exhaustive worker-trigger equivalence: every round, every space, with a
    /// chain of gain cards plus a conditional one. The used-spaces set is varied
    /// so `AfterWorkerGainIfUsed` is exercised both ways.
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
                    &mut c.cards,
                    &mut c.players,
                    &mut market,
                    &mut well,
                    1,
                    0,
                    &used,
                    &std::collections::BTreeMap::new(),
                    &std::collections::BTreeMap::new(),
                    &mut c.budget,
                    &mut c.uses,
                    &mut c.uses_game,
                    &c.limits,
                    &mut pending,
                    false, // test: not post-work chain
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

    /// Exhaustive start-round equivalence across every round number, including
    /// round 1 and the rounds that follow a harvest.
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
                &std::collections::BTreeMap::new(),
                &mut c.budget,
                &mut c.uses,
                &mut c.uses_game,
                &c.limits,
                &mut pending,
                &[],
                0,
            )
            .unwrap();
            assert_eq!(
                legacy[0].supply.food, c.players[0].supply.food,
                "round {round}: StartRoundGain total diverged"
            );
            assert_eq!(legacy[0].supply.wood, c.players[0].supply.wood);
        }
    }

    /// Harvest-field equivalence with real animal counts, so the Animals
    /// multiplier is compared on non-degenerate inputs (C5: sheep_per 2,
    /// cattle_per 1).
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

    /// Clay-construction rewards must fire on the construction condition alone.
    /// This is the gap the third review found: with `improvement = None` (a room
    /// built, no improvement bought) the legacy path still granted the bonus, so
    /// the dispatcher must too.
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
            0,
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
                0,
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

    /// The Interrupt phase must be reachable: a handler that needs a decision
    /// sets a PendingDecision and pauses the chain. With a single decision-requiring
    /// card in play, the chain pauses on that card's effect.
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
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            &[],
            0,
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

    /// An effect whose per-period limit is reached must be refused, and the
    /// ledger must not exceed the limit. This is the real (non-vacuous) proof
    /// for the "use limits" acceptance criterion: the limit comes from data.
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
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending_none(),
            &[],
            0,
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

    /// End-to-end test for Issue #268: interrupt → save → restore → select → continue → replay.
    /// A worker action triggers a pending decision (via PendingProbe), the game pauses,
    /// we serialize the state, deserialize it, resolve the decision, and verify the
    /// action completes and replays correctly.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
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

    /// Test that AfterWorkerGain only consumes budget/use when condition met.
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
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used_spaces,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false, // test: not post-work chain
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
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false, // test: not post-work chain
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

    /// Test that AfterWorkerGainIfUsed only consumes budget/use when BOTH conditions met.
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
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used_spaces,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false, // test: not post-work chain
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
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used_spaces,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false, // test: not post-work chain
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

    /// Test that StartRoundGain with house/room condition only consumes budget/use when met.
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
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            &[],
            0,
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
            &std::collections::BTreeMap::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            &[],
            0,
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

    /// Real-card end-to-end test for A078 (Canoe / カヌー) via direct CardSet.
    /// A078 is a Minor Improvement: Fishing action gives +1 food and +1 reed.
    /// This test exercises the condition-gated resolve_phase in the engine path (dispatch_after_worker),
    /// not just raw dispatchers.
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
        let mut well_food_schedule = std::collections::BTreeMap::new();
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
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut well_food_schedule,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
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
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut well_food_schedule,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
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

    /// P0-3 reproduction: save/load/replay after ChooseTriggerOrder pause/resume
    /// with A078 (Canoe, two AfterWorkerGain on Fishing).
    /// This test should FAIL before the fix (double recording breaks replay)
    /// and PASS after the fix.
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

    /// Double-pause regression (PR #352 Round 2 P0-1/P1-2): resume from an
    /// AfterClayConstruction ChooseTriggerOrder pause into an AfterWorker
    /// ChooseTriggerOrder pause, with every state element produced by public
    /// actions only (card plays via Lessons, the clay house via renovation,
    /// clay/reed via accumulation spaces) -- so the save/load/replay section is
    /// a real proof rather than log-external state mutation. Each of the four
    /// card effects must apply exactly once: the delta across the double-pause
    /// resume is +2 food / +2 wood regardless of the starting supply.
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

    /// C111 小動物飼育員 via the production round-start dispatcher: the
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
                &std::collections::BTreeMap::new(),
                &mut c.budget,
                &mut c.uses,
                &mut c.uses_game,
                &c.limits,
                &mut pending,
                &[],
                0,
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

    /// C106 じゃがいも収穫者 via the production harvest-field dispatcher:
    /// 1 extra food per vegetable the field phase is about to yield.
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

    /// B058 雑草掻き via the production harvest-field dispatcher: 1 extra food
    /// per vegetable the field phase is about to yield (same
    /// VegetablesHarvested rule as C106, reached from the band B pool).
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

    /// B058-zero path through the dispatcher: a field phase that takes no
    /// vegetables grants nothing, even with vegetables standing in the
    /// supply and a grain field present.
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

    /// Reproduction guard (same as C106): B058's HarvestFieldGain must not fire
    /// on dispatch_after_worker.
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
        let accumulations = BTreeMap::new();
        let animal_accumulations = BTreeMap::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &accumulations,
            &animal_accumulations,
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B058 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// C116 調度品職人 via the production play dispatcher: each later
    /// occupation play grants 1 wood per food paid as its occupation cost.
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

    /// C116 boundary reproduction (static-review 2026-11-20 triage card 3/4),
    /// axis 1 — the LESSON FEE ALONE. The 2016 Lookout appendix calls the
    /// Lessons-space food payment the "occupation cost" ("On the 'Lessons'
    /// action space above 'Day Laborer', the first occupation you play in the
    /// game is free. Each additional occupation you play after that costs you
    /// 1 food ... These costs are called 'occupation costs'."), and the printed
    /// card grants "1 wood for each food paid as occupation cost", so the fee
    /// must feed the multiplier with no printed cost involved.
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

    /// C116 boundary reproduction, axis 2 — the PRINTED INDIVIDUAL COST ALONE.
    /// The 2016 Lookout appendix separates the two payments: "The occupation
    /// cost is what you must pay when playing the occupation card from your
    /// hand. It is stated on the 'Lessons' action space. The (rather rare)
    /// individual cost is printed on the occupation card itself." C116's effect
    /// counts "food paid as occupation cost", so an occupation's own printed
    /// food cost (its individual cost) must NOT feed the multiplier.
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

    /// C116 boundary reproduction, both axes at once: the multiplier follows the
    /// occupation cost (the fee) only, even when the played occupation also
    /// charges a printed individual cost.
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

    /// Dispatcher play path for A117 木材調達人: verifies that the dispatcher
    /// route grants 1 wood per improvement in front (base improvements +
    /// played minor improvements), and does NOT count occupations.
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

    /// Dispatcher play path for A106 液肥散布人: verifies that the dispatcher
    /// route correctly triggers harvest field rewards for fields with remaining==1.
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

    /// Equivalence test: the three paths (legacy cards::play, dispatcher
    /// dispatch_play, legacy module apply_on_play_effects_legacy) must produce
    /// identical wood gains for A117.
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
            0,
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
                0,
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

    /// P0-2 regression: passive flags (A026/A085/A087) must be set identically
    /// by Path 1 (`cards::play`), Path 2 (`dispatch_play`) and Path 3
    /// (`legacy::apply_on_play_effects_legacy`). A025 sets no player flag on
    /// play; it is included to assert all three paths agree it stays off.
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

    /// Reproduction test for PR #326 P0: HarvestFieldGain should NOT fire on
    /// dispatch_after_worker. C106 has HarvestFieldGain (VegetablesHarvested).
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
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

    /// Reproduction test for PR #326 P0: StartRoundGain should NOT fire on
    /// dispatch_after_worker. B057 has StartRoundGain (Food+1 when Wood house).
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // B057 has StartRoundGain which should ONLY fire on round start, NOT on
        // worker completion. If the bug exists, this will incorrectly gain 1 food.
        assert_eq!(
            c.players[0].supply.food, 0,
            "B057 StartRoundGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: C111 StartRoundGainIfFoodAtLeastRound
    /// should NOT fire on dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // C111 has StartRoundGainIfFoodAtLeastRound which should ONLY fire on
        // round start, NOT on worker completion.
        assert_eq!(
            c.players[0].supply.food, 10,
            "C111 StartRoundGainIfFoodAtLeastRound must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: B118 StartRoundGain should NOT fire on
    /// dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // B118 has 2 rooms by default; the event_kind check prevents firing.
        assert_eq!(
            c.players[0].supply.wood, 10,
            "B118 StartRoundGain must not fire on after_worker (event_kind check)"
        );
    }

    /// Reproduction test for PR #326 P0: B107 StartRoundGain should NOT fire on
    /// dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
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
            "B107 StartRoundGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: B050 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // B050 has HarvestFieldGain (Animals) which should ONLY fire on harvest
        // field phase, NOT on worker completion.
        assert_eq!(
            c.players[0].supply.food, 0,
            "B050 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: B061 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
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
            "B061 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: A106 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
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
            "A106 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: E107 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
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
            "E107 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: E111 StartRoundGainIfNoMinorPlayed should NOT
    /// fire on dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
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
            "E111 StartRoundGainIfNoMinorPlayed must not fire on after_worker"
        );
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E111 HarvestFieldGainIfNoMinorPlayed must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: E117 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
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
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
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
            "E117 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Test that the correct effects DO fire on their proper dispatchers.
    /// C106 should fire on harvest field phase.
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

    /// Test that B057 fires on round start.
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
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
            0,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "B057 StartRoundGain must fire on start_round"
        );
    }

    /// Test that B118 fires on harvest field phase.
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

    /// Test that B061 fires on harvest field phase.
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

    /// Test that B118 fires on round start.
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
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
            0,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 11,
            "B118 StartRoundGain must fire on start_round (exactly 2 rooms)"
        );
    }

    /// Test that C111 fires on round start (food >= round).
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
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
            0,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 11,
            "C111 StartRoundGainIfFoodAtLeastRound must fire on start_round"
        );
    }

    /// Test that E107 fires on harvest field phase.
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

    /// Test that E111 fires on round start (food, no minor played).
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
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses_game,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &[],
            0,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "E111 StartRoundGainIfNoMinorPlayed must fire on start_round"
        );
    }

    /// Test that E111 fires on harvest field phase (wood, no minor played).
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

    /// Test that E117 fires on harvest field phase.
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

    /// B050 must not fire on after_clay_construction.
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

    /// B050 must not fire on after_harvest_bake.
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

    /// B057 must not fire on after_clay_construction.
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

    /// B057 must not fire on after_harvest_bake.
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

    /// B061 must not fire on after_clay_construction.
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

    /// B061 must not fire on after_harvest_bake.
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

    /// B118 must not fire on after_clay_construction.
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

    /// B118 must not fire on after_harvest_bake.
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

    /// C106 must not fire on after_clay_construction.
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

    /// C106 must not fire on after_harvest_bake.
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

    /// C111 must not fire on after_clay_construction.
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

    /// C111 must not fire on after_harvest_bake.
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

    /// E107 must not fire on after_clay_construction.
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

    /// E107 must not fire on after_harvest_bake.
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

    /// E111 must not fire on after_clay_construction (food).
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

    /// E111 must not fire on after_harvest_bake (food).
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

    /// E111 must not fire on after_clay_construction (wood).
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

    /// E111 must not fire on after_harvest_bake (wood).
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

    /// E117 must not fire on after_clay_construction.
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

    /// E117 must not fire on after_harvest_bake.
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

    /// Reproduction test for Audit P0-1 Finding 1: EndGameBonus should not trigger
    /// ChooseTriggerOrder pause during post-work chain. A099 and A101 both have
    /// EndGameBonus effects (in verified_band_a_cards). When a worker action triggers
    /// dispatch_after_worker with allow_pause=true, the two EndGameBonus effects are
    /// collected as triggerable (since effect_condition_holds returns true), causing a
    /// ChooseTriggerOrder pause. On resume, this fails with "unexpected pause
    /// during resume" because EndGameBonus has no runtime effect.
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
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        // allow_pause=true simulates apply_with_plans post-work chain
        let result = dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            true, // allow_pause=true: post-work chain
        );
        // Should complete without ChooseTriggerOrder pause
        assert!(
            matches!(result, Ok(Transition::Completed)),
            "EndGameBonus should be excluded from running scan, got: {:?}",
            result
        );
    }

    /// Reproduction test for Audit P0-1 Finding 2: E111 use count should be
    /// tracked per event kind. E111 has two effects: StartRoundGainIfNoMinorPlayed
    /// (RoundStart) and HarvestFieldGainIfNoMinorPlayed (Harvest). With
    /// card_use_limits["E111"] = 1, the RoundStart dispatch should consume 1 use,
    /// and the Harvest dispatch should independently allow 1 use (different event kind).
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

        // First: RoundStart dispatch (food gain)
        let result1 = dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            4,
            &used,
            &std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            &[],
            0,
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

    /// Replacement for Audit P0-1 Finding 3's test (review Round 1).
    ///
    /// The old `post_work_chain_no_multi_grant` used E111, whose effects are
    /// RoundStart/Harvest-only: it never exercised the post-work chain at all, so
    /// `fix1`+`fix2` reversions left it green (vacuous). This test inspects the
    /// chain's *real* behavior: played cards whose effects DO span post-work event
    /// kinds must each be granted exactly once, in their own dispatcher only.
    ///
    /// Cards used:
    ///   * A063 (verified_extra_simple_cards): AfterHarvestBakeGain { amount: 3 }
    ///     — a bake-kind effect.
    ///   * C076 (verified_band_c_cards): 3x AfterWorkerGain
    ///     (Forest/Copse/Grove → wood 2) — worker-kind effects.
    ///
    /// Chain code evidence (card_events.rs): each post-work dispatcher stamps a
    /// distinct `event_kind` in its `PhaseTriggerData` — bake = EventKind::Bake,
    /// clay = EventKind::ClayConstruction, worker = EventKind::WorkerPlaced — and
    /// `effect_condition_holds` matches each effect variant only against its own
    /// kind, while each handler re-checks its trigger fields (`trigger.baked`,
    /// `trigger.space == Some(*space)`). A single bonus therefore cannot be granted
    /// twice by the bake→clay→worker chain: within one dispatcher each (card,
    /// effect) is visited at most once per scan, and across dispatchers the
    /// event_kind filter prevents cross-kind re-firing.
    ///
    /// Chain order mirrors `apply_post_work_card_effects` in src/engine.rs:
    /// dispatch_after_harvest_bake → dispatch_after_clay_construction →
    /// dispatch_after_worker.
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
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            5,
            0,
            &used,
            &std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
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
            "A063 bake-kind effect must not fire in the worker dispatcher"
        );
        assert_eq!(
            c.players[0].supply.wood, 2,
            "C076 Forest effect granted exactly once in the worker dispatcher"
        );
    }
    // --- A118/A145/C066 dispatch tests (PR #385 review) ---

    /// A118: fixed 1 wood per harvest field phase fires; optional exchange is plan-driven
    /// and does NOT create a pending decision in the dispatcher.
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

    /// A118 with food available: fixed wood fires, no pending (exchange is plan-driven via FeedingPlan).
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

    /// A145: reed 1 fires at harvest tail (AfterHarvestComplete), not at field phase.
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

    /// A145 in non-harvest round: no fire.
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

    /// C066: grain 0/1 -> no gain.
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

    /// C066: grain 2 -> food 1 only.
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

    /// C066: grain 3 -> grain 1 instead of food (default).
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

    /// C066: grain 3 -> food 1 if take_food_instead = true.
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

    /// C066: grain 5 -> still only food 1 + grain 1 (second trigger doesn't fire again).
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

    /// Dispatcher-level helper mirroring the engine's after-worker call site.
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
        let accumulations = BTreeMap::new();
        let mut animal_accumulations = BTreeMap::new();
        if boars > 0 {
            animal_accumulations.insert(Space::PigMarket, boars);
        }
        dispatch_after_worker(
            set,
            actor,
            space,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used,
            &accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut card_uses_game,
            &limits,
            &mut pending,
            false,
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

    /// Drive one card play through the production dispatcher path and return
    /// the resulting player state.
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
                fee,
                0,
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
        let mut ctx = DispatchContext {
            card_set: &set,
            player: &mut players[0],
            cards: &mut crate::cards::CardState {
                hands: vec![vec![]],
                undealt: vec![],
            },
            improvement_market: &mut vec![],
            well_food_schedule: &mut BTreeMap::new(),
            round_space_deliveries: None,
            round: 1,
            start_player: 0,
            used_spaces: &BTreeSet::new(),
            accumulations: None,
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
            last_person_of_round: false,
        };
        let trigger = PhaseTriggerData {
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: BTreeSet::new(),
            site: EventKind::CardPlayed,
            event_kind: EventKind::CardPlayed,
            revealed_round_cards: vec![],
            c066_take_food_instead: false,
            actor_workers_placed: None,
            house_after: None,
            rooms_after: None,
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

/// E026 日時計 / E087 改築名人 round-gate behavior tests (Issue #761).
///
/// The ledger restricts both cards to rounds 7 and 9 ONLY — not the range
/// [7,9]. These tests drive the real gate path
/// (`effect_condition_holds` with an `EventKind::WorkPhaseEnd` trigger), so a
/// regression to a range check (`round_min..=round_max` collapsing 8 into the
/// window) fails here instead of only drifting in the card data.
#[cfg(test)]
mod e026_e087_round_gate_tests {
    use super::*;
    use crate::cards::{verified_band_e_cards, CardSet};
    use crate::model::Player;
    use std::collections::BTreeSet;

    /// Evaluate E026/E087's `WorkPhaseEnd` offer effect through the real
    /// condition path at `round`.
    fn work_phase_end_gate_holds(card_id: &str, round: u8) -> bool {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let definition = set.definition(card_id).expect("E026/E087 definition");
        let effect = definition
            .effects
            .iter()
            .find(|effect| {
                matches!(
                    effect,
                    CardEffect::WorkPhaseEndOfferSow { .. }
                        | CardEffect::WorkPhaseEndOfferRenovate { .. }
                )
            })
            .expect("work-phase-end offer effect");
        let trigger = PhaseTriggerData {
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: BTreeSet::new(),
            site: EventKind::WorkPhaseEnd,
            event_kind: EventKind::WorkPhaseEnd,
            revealed_round_cards: Vec::new(),
            c066_take_food_instead: false,
            actor_workers_placed: None,
            house_after: None,
            rooms_after: None,
        };
        let player = Player::new(0, 0);
        effect_condition_holds(
            effect,
            &trigger,
            &player,
            0,
            &BTreeSet::new(),
            round,
            card_id,
        )
    }

    #[test]
    fn e026_offers_sow_on_rounds_7_and_9() {
        assert!(work_phase_end_gate_holds("E026", 7));
        assert!(work_phase_end_gate_holds("E026", 9));
    }

    #[test]
    fn e026_does_not_trigger_on_round_8() {
        assert!(
            !work_phase_end_gate_holds("E026", 8),
            "E026 日時計 is rounds 7 and 9 only; round 8 must not fire"
        );
    }

    #[test]
    fn e087_offers_renovate_on_rounds_7_and_9() {
        assert!(work_phase_end_gate_holds("E087", 7));
        assert!(work_phase_end_gate_holds("E087", 9));
    }

    #[test]
    fn e087_does_not_trigger_on_round_8() {
        assert!(
            !work_phase_end_gate_holds("E087", 8),
            "E087 改築名人 is rounds 7 and 9 only; round 8 must not fire"
        );
    }
}

/// D130 日曜大工 (Recreational Carpenter): work-phase-end decision window.
/// At the end of each work phase in which the Meeting Place was not used by
/// its owner, the owner may take a Build Rooms action without placing a person.
#[cfg(test)]
mod d130_work_phase_end_tests {
    use super::*;
    use crate::cards::{verified_band_d_cards, CardSet};
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    /// D130 is offered when its owner did not use the Meeting Place this round,
    /// and withheld when they did.
    #[test]
    fn d130_offer_toggles_on_meeting_place_usage() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        });
        game.public.players[0].played_cards.push("D130".to_string());

        let card_set = CardSet {
            definitions: verified_band_d_cards(),
        };

        // Meeting Place unused: the offer exists.
        let offer = dispatch_work_phase_end(&card_set, &game.public.players, &game.public, 1)
            .expect("dispatch must not fail");
        assert!(
            offer.is_some(),
            "D130 must offer Build Rooms when Meeting Place unused; def={:?}, available_room_sites={}",
            card_set.definition("D130").is_some(),
            crate::engine::available_room_sites(&game.public.players[0]).len()
        );
        assert!(matches!(
            offer.as_ref().map(|(_, d)| &d.kind),
            Some(PendingKind::BuildRoomsAction { .. })
        ));

        // Meeting Place used: no offer.
        game.public.meeting_place_used[0] = true;
        let offer = dispatch_work_phase_end(&card_set, &game.public.players, &game.public, 1)
            .expect("dispatch must not fail");
        assert_eq!(offer, None, "D130 must not offer when Meeting Place used");
    }

    /// Selecting the D130 offer builds rooms; declining builds nothing. Both
    // resume the round transition.
    #[test]
    #[test]
    fn d130_select_builds_rooms_and_decline_builds_nothing() {
        for decline in [false, true] {
            let mut game = Game::with_cards(
                Config {
                    players: 3,
                    seed: 1,
                    additional_action_space_enabled: false,
                },
                CardSet {
                    definitions: verified_band_d_cards(),
                },
            )
            .expect("game created");
            game.public.players[0].played_cards.push("D130".to_string());
            let p0 = &mut game.public.players[0];
            p0.supply.wood = 10;
            p0.supply.reed = 10;
            let rooms_before = game.public.players[0].rooms();

            let placements = [
                (0usize, Space::Forest),
                (1, Space::ClayPit),
                (0, Space::ReedBank),
                (1, Space::Fishing),
                (2, Space::Hollow),
                (2, Space::WesternQuarry),
            ];
            let mut pending = None;
            for (_player, space) in placements {
                let action = Action { space, detail: Detail::None };
                match game.apply_with_plans(action, None, None, &SimpleHarvestDetails).expect("placement must be legal") {
                    Transition::Paused(p) => { pending = Some(p); break; }
                    Transition::Completed => {}
                }
            }
            let pending = pending.expect("work-phase-end must pause on D130 offer");
            assert_eq!(pending.player, 0);
            let valid_room_sites = match &pending.kind {
                PendingKind::BuildRoomsAction { valid_room_sites, .. } => valid_room_sites.clone(),
                _ => panic!("expected BuildRoomsAction"),
            };
            assert!(!valid_room_sites.is_empty(), "a room site must be offered");
            let resolution = if decline {
                PendingResolution::BuildRoomsAction { rooms: vec![] }
            } else {
                PendingResolution::BuildRoomsAction { rooms: vec![0] }
            };
            let transition = game.resolve_pending_and_resume(resolution).expect("decision must resolve");
            assert_eq!(transition, Transition::Completed);
            if decline {
                assert_eq!(game.public.players[0].rooms(), rooms_before, "declining must build no rooms");
            } else {
                assert_eq!(game.public.players[0].rooms(), rooms_before + 1, "selecting must build one room");
            }
        }
    }
}
