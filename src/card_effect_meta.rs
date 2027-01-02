//! Per-effect dispatch phases, public tags and registry event buckets.
//!
//! The exhaustive table is shared by the dispatch scan, `CardEffect::public_tag`
//! and the registry builder. A phase determines resolution order, while an
//! event kind selects candidates. Neither can be inferred from the other.
//! `scripts/audit_card_effect_meta.py` checks the phases and public tags
//! against `data/card-effect-meta.json`.

use crate::cards::{CardEffect, PassiveRule, PlowFieldTrigger, SpendResourceTrigger};
use crate::registry::EventKind;
use serde::{Deserialize, Serialize};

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

impl TriggerPhase {
    /// Stable snake_case name (matches the serde representation).
    pub const fn as_str(self) -> &'static str {
        match self {
            TriggerPhase::Replace => "replace",
            TriggerPhase::Before => "before",
            TriggerPhase::Core => "core",
            TriggerPhase::After => "after",
            TriggerPhase::Interrupt => "interrupt",
            TriggerPhase::BeforeWorker => "before_worker",
        }
    }
}

/// Metadata for one effect, including any payload-dependent choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectMeta {
    pub phase: TriggerPhase,
    pub tag: &'static str,
    /// Ordered registry entries. Effects handled outside the index use an empty slice.
    pub event_kinds: &'static [EventKind],
}

impl EffectMeta {
    /// Construct metadata without registry entries.
    pub const fn new(phase: TriggerPhase, tag: &'static str) -> Self {
        row(phase, tag, &[])
    }
}

const fn row(
    phase: TriggerPhase,
    tag: &'static str,
    event_kinds: &'static [EventKind],
) -> EffectMeta {
    EffectMeta {
        phase,
        tag,
        event_kinds,
    }
}

pub fn passive_phase(rule: &PassiveRule) -> TriggerPhase {
    passive_trigger(rule).0
}

fn passive_trigger(rule: &PassiveRule) -> (TriggerPhase, &'static [EventKind]) {
    match rule {
        PassiveRule::SpecialFoodFirstAccumulationLivestock => {
            (TriggerPhase::After, &[EventKind::WorkerPlaced])
        }
        _ => (TriggerPhase::Before, &[]),
    }
}

fn plow_trigger(trigger: &PlowFieldTrigger) -> (TriggerPhase, &'static [EventKind]) {
    match trigger {
        PlowFieldTrigger::OnPlay => (TriggerPhase::Before, &[EventKind::CardPlayed]),
        PlowFieldTrigger::AfterMinorFromHand => (TriggerPhase::After, &[EventKind::CardPlayed]),
        PlowFieldTrigger::AfterMajorImprovement => {
            (TriggerPhase::After, &[EventKind::ClayConstruction])
        }
        PlowFieldTrigger::AfterWorkerSpaces { .. }
        | PlowFieldTrigger::AfterWorkerSpacesIfUsed { .. }
        | PlowFieldTrigger::BeforeUnconditionalSow
        | PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
            (TriggerPhase::After, &[EventKind::WorkerPlaced])
        }
    }
}

fn spend_resource_events(trigger: &SpendResourceTrigger) -> &'static [EventKind] {
    match trigger {
        SpendResourceTrigger::AfterWorkerSpaces { .. } => &[EventKind::WorkerPlaced],
        SpendResourceTrigger::AfterBakeBread => &[EventKind::AfterBakeBread],
        SpendResourceTrigger::HarvestStart
        | SpendResourceTrigger::HarvestFieldPhase
        | SpendResourceTrigger::HarvestFeeding
        | SpendResourceTrigger::HarvestAfterFeeding => &[],
    }
}

/// Each variant declares its phase, public tag and registry entries in one row.
pub fn meta(effect: &CardEffect) -> EffectMeta {
    use EventKind::*;

    match effect {
        CardEffect::AdditionalPlayCostInRounds { .. } => {
            row(TriggerPhase::Before, "additional_play_cost_in_rounds", &[])
        }
        CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => row(
            TriggerPhase::After,
            "after_animal_acquisition_bonus_points",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => row(
            TriggerPhase::After,
            "after_animal_market_optional_buy_same_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyImprovementPlaceOnCard { .. } => row(
            TriggerPhase::After,
            "after_any_improvement_place_on_card",
            &[],
        ),
        CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { .. } => row(
            TriggerPhase::After,
            "after_any_player_renovation_to_house_gain_per_room",
            &[ClayConstruction],
        ),
        CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse { .. } => row(
            TriggerPhase::After,
            "after_any_player_renovation_gain_while_stone_house",
            &[ClayConstruction],
        ),
        CardEffect::AfterAnyWoodRoomBuildGain { .. } => row(
            TriggerPhase::After,
            "after_any_wood_room_build_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterAnyWorkerGain { .. } => row(
            TriggerPhase::After,
            "after_any_worker_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyWorkerBonusPoints { .. } => row(
            TriggerPhase::After,
            "after_any_worker_bonus_points",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => row(
            TriggerPhase::After,
            "after_any_worker_gain_by_count_if_not_actor",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyWorkerOthersGain { .. } => row(
            TriggerPhase::After,
            "after_any_worker_others_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyWorkerPigMarketGain { .. } => row(
            TriggerPhase::After,
            "after_any_worker_pig_market_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. } => row(
            TriggerPhase::After,
            "after_any_worker_pig_market_gain_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyWorkerQuarryGain { .. } => row(
            TriggerPhase::After,
            "after_any_worker_quarry_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyWorkerPlaceOnCard { .. } => {
            row(TriggerPhase::After, "after_any_worker_place_on_card", &[])
        }
        CardEffect::AfterAnyWorkerWoodlandPairGain { .. } => row(
            TriggerPhase::After,
            "after_any_worker_woodland_pair_gain",
            &[WorkerPlaced],
        ),
        // Settled directly during baking, including granted bakes.
        CardEffect::AfterBakeBreadGainIfAnimal { .. } => {
            row(TriggerPhase::After, "after_bake_bread_gain_if_animal", &[])
        }
        CardEffect::AfterBakeBreadOptionalExchange { .. } => row(
            TriggerPhase::Interrupt,
            "after_bake_bread_optional_exchange",
            &[AfterBakeBread],
        ),
        CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => row(
            TriggerPhase::After,
            "after_build_room_optional_family_growth",
            &[WorkerPlaced],
        ),
        CardEffect::AfterCardPlayGainFromCard { .. } => {
            row(TriggerPhase::After, "after_card_play_gain_from_card", &[])
        }
        CardEffect::AfterClayConstructionGain { .. } => row(
            TriggerPhase::After,
            "after_clay_construction_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterClaySpacePlaceClayToPlow => row(
            TriggerPhase::After,
            "after_clay_space_place_clay_to_plow",
            &[WorkerPlaced],
        ),
        CardEffect::AfterFenceBuildExchange { .. } => row(
            TriggerPhase::After,
            "after_fence_build_exchange",
            &[WorkerPlaced],
        ),
        CardEffect::AfterFenceBuildStable { .. } => row(
            TriggerPhase::After,
            "after_fence_build_stable",
            &[WorkerPlaced],
        ),
        CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { .. } => row(
            TriggerPhase::After,
            "after_fence_build_place_food_on_round_spaces",
            &[WorkerPlaced],
        ),
        CardEffect::AfterFenceNewPastureGain { .. } => row(
            TriggerPhase::After,
            "after_fence_new_pasture_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterFencePlaceSheepOnLargePasture { .. } => row(
            TriggerPhase::After,
            "after_fence_place_sheep_on_large_pasture",
            &[WorkerPlaced],
        ),
        CardEffect::AfterFireplaceUpgradeGain { .. } => row(
            TriggerPhase::After,
            "after_fireplace_upgrade_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => row(
            TriggerPhase::After,
            "after_grain_utilization_place_food_for_bonus_point",
            &[WorkerPlaced],
        ),
        CardEffect::AfterHarvestBakeGain { .. } => {
            row(TriggerPhase::After, "after_harvest_bake_gain", &[Bake])
        }
        CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => row(
            TriggerPhase::After,
            "after_harvest_choose_gain_if_at_least",
            &[AfterHarvestComplete],
        ),
        CardEffect::AfterHarvestGain { .. } => row(
            TriggerPhase::After,
            "after_harvest_gain",
            &[AfterHarvestComplete],
        ),
        CardEffect::AfterHarvestGainIfAtLeast { .. } => row(
            TriggerPhase::After,
            "after_harvest_gain_if_at_least",
            &[AfterHarvestComplete],
        ),
        CardEffect::AfterHarvestGainPointsIfHouse { .. } => row(
            TriggerPhase::After,
            "after_harvest_gain_points_if_house",
            &[AfterHarvestComplete],
        ),
        CardEffect::AfterHarvestOptionalExchange { .. } => row(
            TriggerPhase::After,
            "after_harvest_optional_exchange",
            &[AfterHarvestComplete],
        ),
        CardEffect::AfterHarvestOptionalPurchase => row(
            TriggerPhase::After,
            "after_harvest_optional_purchase",
            &[AfterHarvestComplete],
        ),
        CardEffect::AfterHarvestPlaceOnCard { .. } => {
            row(TriggerPhase::After, "after_harvest_place_on_card", &[])
        }
        CardEffect::ReturningHomePlaceOnCard { .. } => row(
            TriggerPhase::After,
            "returning_home_place_on_card",
            &[RoundEnd],
        ),
        CardEffect::AfterImprovementChooseGain { .. } => row(
            TriggerPhase::Interrupt,
            "after_improvement_choose_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterImprovementGain { .. } => row(
            TriggerPhase::After,
            "after_improvement_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterImprovementGainAnimalIfMajor { .. } => row(
            TriggerPhase::After,
            "after_improvement_gain_animal_if_major",
            &[],
        ),
        CardEffect::AfterImprovementGainIfPrintedCost { .. } => row(
            TriggerPhase::After,
            "after_improvement_gain_if_printed_cost",
            &[CardPlayed],
        ),
        CardEffect::AfterImprovementGainPrintedCost => row(
            TriggerPhase::After,
            "after_improvement_gain_printed_cost",
            &[ClayConstruction],
        ),
        CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood { .. } => row(
            TriggerPhase::After,
            "after_improvement_pay_printed_cost_building_resource_for_food",
            &[ClayConstruction],
        ),
        CardEffect::AfterImprovementPlayedGain { .. } => row(
            TriggerPhase::After,
            "after_improvement_played_gain",
            &[ImprovementPlayed],
        ),
        CardEffect::AfterMajorImprovementPlaceOnCard { .. } => row(
            TriggerPhase::After,
            "after_major_improvement_place_on_card",
            &[],
        ),
        CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. } => row(
            TriggerPhase::After,
            "after_major_improvement_place_on_round_spaces",
            &[ClayConstruction],
        ),
        // A131 工芸指南: the free-play offer rides the major-improvement
        // purchase dispatch (the C115 種まき人 clay-construction family).
        CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => row(
            TriggerPhase::After,
            "after_craft_major_improvement_play_occupations",
            &[ClayConstruction],
        ),
        CardEffect::AfterOccupationBuildStableAtCounts { .. } => row(
            TriggerPhase::After,
            "after_occupation_build_stable_at_counts",
            &[CardPlayed],
        ),
        CardEffect::AfterOccupationBakeBread => row(
            TriggerPhase::After,
            "after_occupation_bake_bread",
            &[CardPlayed],
        ),
        CardEffect::AfterOccupationGain { .. } => {
            row(TriggerPhase::After, "after_occupation_gain", &[CardPlayed])
        }
        // E163 女パトロン: the mandatory building-resource choice follows the
        // owner's later occupation play (dispatch_play's after-occupation scan).
        CardEffect::AfterOccupationChooseGain { .. } => row(
            TriggerPhase::After,
            "after_occupation_choose_gain",
            &[CardPlayed],
        ),
        CardEffect::AfterOccupationGainPerFoodCost { .. } => row(
            TriggerPhase::After,
            "after_occupation_gain_per_food_cost",
            &[CardPlayed],
        ),
        CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. } => row(
            TriggerPhase::After,
            "after_occupation_play_optional_pay_for_food_per_occupation",
            &[CardPlayed],
        ),
        CardEffect::AfterOccupationPlayOrderReward { .. } => row(
            TriggerPhase::After,
            "after_occupation_play_order_reward",
            &[CardPlayed],
        ),
        CardEffect::AfterOtherPlayerFifthPersonGain { .. } => row(
            TriggerPhase::After,
            "after_other_player_fifth_person_gain",
            &[AfterFamilyGrowth],
        ),
        CardEffect::AfterOtherPlayerRenovationGain { .. } => row(
            TriggerPhase::After,
            "after_other_player_renovation_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterOtherPlayerRenovationToHouseGain { .. } => row(
            TriggerPhase::After,
            "after_other_player_renovation_to_house_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterOtherPlayerRoomBuildGain { .. } => row(
            TriggerPhase::After,
            "after_other_player_room_build_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterOtherPlayerWorkerGain { .. } => row(
            TriggerPhase::After,
            "after_other_player_worker_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterOwnFamilyGrowthGain { .. } => row(
            TriggerPhase::After,
            "after_own_family_growth_gain",
            &[AfterFamilyGrowth],
        ),
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => row(
            TriggerPhase::After,
            "after_placement_gain_if_improvements_equal_occupations",
            &[CardPlayed],
        ),
        CardEffect::AfterReedBankExchangeReedForVegetable => row(
            TriggerPhase::After,
            "after_reed_bank_exchange_reed_for_vegetable",
            &[WorkerPlaced],
        ),
        CardEffect::AfterRenovationOptionalExchange { .. } => row(
            TriggerPhase::After,
            "after_renovation_optional_exchange",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationBuildStable { .. } => row(
            TriggerPhase::After,
            "after_renovation_build_stable",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => row(
            TriggerPhase::After,
            "after_renovation_cancel_own_round_space_deliveries",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationGain { .. } => row(
            TriggerPhase::After,
            "after_renovation_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationGainPerStabledPasture { .. } => row(
            TriggerPhase::After,
            "after_renovation_gain_per_stabled_pasture",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. } => row(
            TriggerPhase::After,
            "after_renovation_gain_food_and_points_if_round_in_range",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationInRounds { .. } => row(
            TriggerPhase::After,
            "after_renovation_in_rounds",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationPlaceOnRoundSpaces { .. } => row(
            TriggerPhase::After,
            "after_renovation_place_on_round_spaces",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. } => row(
            TriggerPhase::After,
            "after_renovation_place_on_round_spaces_repeating",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { .. } => row(
            TriggerPhase::After,
            "after_renovation_place_on_round_spaces_stacking",
            &[ClayConstruction],
        ),
        CardEffect::AfterRenovationRestockCard { .. } => {
            row(TriggerPhase::After, "after_renovation_restock_card", &[])
        }
        CardEffect::AfterRoomBuildGain { .. } => row(
            TriggerPhase::After,
            "after_room_build_gain",
            &[ClayConstruction],
        ),
        CardEffect::AfterRoomBuildDiscountedImprovementAction { .. } => row(
            TriggerPhase::After,
            "after_room_build_discounted_improvement_action",
            &[ClayConstruction],
        ),
        CardEffect::AfterRoomBuildPerRoomFoodPoints { .. } => row(
            TriggerPhase::After,
            "after_room_build_per_room_food_points",
            &[ClayConstruction],
        ),
        CardEffect::AfterRoomBuildPlaceOnCard { .. } => {
            row(TriggerPhase::After, "after_room_build_place_on_card", &[])
        }
        CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. } => row(
            TriggerPhase::After,
            "after_room_build_place_on_round_spaces",
            &[WorkerPlaced],
        ),
        CardEffect::AfterSowExtraCropOnPastureAdjacent { .. } => row(
            TriggerPhase::After,
            "after_sow_extra_crop_on_pasture_adjacent",
            &[AfterSow],
        ),
        // A065 pays before sowing, outside the event index.
        CardEffect::AfterSowGain { .. } => row(TriggerPhase::Before, "before_sow_gain", &[]),
        CardEffect::AfterSowGainIfSownAtLeast { .. } => row(
            TriggerPhase::After,
            "after_sow_gain_if_sown_at_least",
            &[AfterSow],
        ),
        CardEffect::AfterSowGainIfVegetableSown { .. } => row(
            TriggerPhase::After,
            "after_sow_gain_if_vegetable_sown",
            &[AfterSow],
        ),
        CardEffect::AfterSowGainPerDistinctCrop { .. } => row(
            TriggerPhase::After,
            "after_sow_gain_per_distinct_crop",
            &[WorkerPlaced],
        ),
        // Granted sows without a worker space use the separate AfterSow dispatch.
        CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. } => row(
            TriggerPhase::After,
            "after_sow_gain_per_distinct_crop_including_grants",
            &[AfterSow, WorkerPlaced],
        ),
        CardEffect::AfterSowGainPerStable { .. } => row(
            TriggerPhase::After,
            "after_sow_gain_per_stable",
            &[AfterSow],
        ),
        CardEffect::AfterSowGainPerVegetableField { .. } => row(
            TriggerPhase::After,
            "after_sow_gain_per_vegetable_field",
            &[AfterSow],
        ),
        CardEffect::AfterSowGainWithRoundAlternative { .. } => row(
            TriggerPhase::After,
            "after_sow_gain_with_round_alternative",
            &[AfterSow],
        ),
        CardEffect::AfterStableBuiltGainFood { .. } => row(
            TriggerPhase::After,
            "after_stable_built_gain_food",
            &[WorkerPlaced],
        ),
        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. } => row(
            TriggerPhase::After,
            "after_stable_build_place_food_on_round_spaces",
            &[WorkerPlaced],
        ),
        CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. } => row(
            TriggerPhase::After,
            "after_stable_build_place_good_on_round_spaces",
            &[WorkerPlaced],
        ),
        CardEffect::AfterStableOrdinalGain { .. } => row(
            TriggerPhase::After,
            "after_stable_ordinal_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterTurnMultipleStablesGainAnimal { .. } => row(
            TriggerPhase::After,
            "after_turn_multiple_stables_gain_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. } => row(
            TriggerPhase::After,
            "after_work_phase_gain_if_resource_greater_than",
            &[WorkPhaseEnd],
        ),
        CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood { .. } => row(
            TriggerPhase::After,
            "end_of_work_phase_gain_per_accumulation_space_with_good",
            &[WorkPhaseEnd],
        ),
        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { .. } => row(
            TriggerPhase::After,
            "after_worker_accumulation_at_most_grant_improvement_action",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerAccumulationCountGain { .. } => row(
            TriggerPhase::After,
            "after_worker_accumulation_count_gain",
            &[WorkerPlaced],
        ),
        // C154 双子の研究者: the optional point purchase is offered after an
        // accumulation-space placement (the handler re-checks the pair).
        CardEffect::AfterWorkerAccumulationPairBuyPoints { .. } => row(
            TriggerPhase::After,
            "after_worker_accumulation_pair_buy_points",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. } => row(
            TriggerPhase::After,
            "after_worker_animal_market_adjacent_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerBonusPoints { .. } => row(
            TriggerPhase::After,
            "after_worker_bonus_points",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. } => row(
            TriggerPhase::After,
            "after_worker_build_room_and_stable_gain_animal_by_house",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerChoiceGain { .. } => row(
            TriggerPhase::After,
            "after_worker_choice_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceAddUnderCrop => row(
            TriggerPhase::After,
            "after_worker_space_add_under_crop",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGain { .. } => {
            row(TriggerPhase::After, "after_worker_gain", &[WorkerPlaced])
        }
        CardEffect::AfterWorkerGainAnimal { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_animal_if_home_empty",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainBundle { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_bundle",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainByOtherAccumulation { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_by_other_accumulation",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainFromCard { .. } => {
            row(TriggerPhase::After, "after_worker_gain_from_card", &[])
        }
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_if_animal_accumulation_at_least",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_if_fences_at_least_round",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainIfOwnsAnimal { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_if_owns_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_if_pre_harvest_revealed_card",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainIfRevealedInRounds { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_if_revealed_in_rounds",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_if_same_good_accumulation_used",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainIfStockAtMost { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_if_stock_at_most",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainIfUsed { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_if_used",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainInRounds { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_in_rounds",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainOtherAccumulationFood { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_other_accumulation_food",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainPerAnimal { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_per_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainPerBakingImprovement { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_per_baking_improvement",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainPerMarketAnimal { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_per_market_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGainPerNewAnimal { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_per_new_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalBundleGain { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_bundle_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_buy_animal_from_table",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerDayLaborerChoice { .. } => row(
            TriggerPhase::After,
            "after_worker_day_laborer_choice",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerDayLaborerBuildOrRenovate { .. } => row(
            TriggerPhase::After,
            "after_worker_day_laborer_build_or_renovate",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalBuyBuildingResource { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_buy_building_resource",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_buy_specific_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalExchange { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_exchange",
            &[WorkerPlaced],
        ),
        CardEffect::BeforePayOccupationCostOptionalExchange { .. } => row(
            TriggerPhase::BeforeWorker,
            "before_pay_occupation_cost_optional_exchange",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_family_growth_for_penalty",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalMultiExchange { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_multi_exchange",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_pay_for_food_per_person_and_good",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalPayGoodGainAnimal { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_pay_good_gain_animal",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals { .. } => row(
            TriggerPhase::After,
            "after_worker_day_laborer_replace_food_with_animals",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_take_other_accumulation",
            &[WorkerPlaced],
        ),
        // D093 羊調査員: resolved by the engine's inline post-work offer;
        // the registry still indexes it under WorkerPlaced so the generic
        // after-worker scan reaches the card.
        CardEffect::AfterWorkerOptionalReturnPlacedPersonHome { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_return_placed_person_home",
            &[WorkerPlaced],
        ),
        // A092 養父母: resolved by the engine's inline post-work offer;
        // the registry still indexes it under WorkerPlaced so the generic
        // after-worker scan reaches the card.
        CardEffect::AdoptNewbornPayToActSameRound { .. } => row(
            TriggerPhase::After,
            "adopt_newborn_pay_to_act_same_round",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalTakeBuildingResource { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_take_building_resource",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOrdinalAccumulationGain { .. } => row(
            TriggerPhase::After,
            "after_worker_ordinal_accumulation_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerPayToScheduleFood { .. } => row(
            TriggerPhase::After,
            "after_worker_pay_to_schedule_food",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerPlaceOnCard { .. } => row(
            TriggerPhase::After,
            "after_worker_place_on_card",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerPlowExtraFromCard { .. } => row(
            TriggerPhase::After,
            "after_worker_plow_extra_from_card",
            &[],
        ),
        CardEffect::AfterWorkerRoundGatedGain { .. } => row(
            TriggerPhase::After,
            "after_worker_round_gated_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerScheduleFood { .. } => row(
            TriggerPhase::After,
            "after_worker_schedule_food",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. } => row(
            TriggerPhase::After,
            "after_worker_space_add_crop_to_single_crop_type_fields",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceBakeBread { .. } => row(
            TriggerPhase::After,
            "after_worker_space_bake_bread",
            &[WorkerPlaced],
        ),
        CardEffect::AfterLastAccumulationSpaceBakeBread => row(
            TriggerPhase::After,
            "after_last_accumulation_space_bake_bread",
            &[WorkerPlaced],
        ),
        // B027 工具箱: the post-turn workshop build offer rides the
        // after-worker snapshot diff.
        CardEffect::AfterTurnBuildWorkshopGrant => row(
            TriggerPhase::After,
            "after_turn_build_workshop_grant",
            &[WorkerPlaced],
        ),
        // C048 農園: the post-turn unused-farmyard-space food grant rides
        // the after-worker snapshot diff.
        CardEffect::AfterTurnUnusedFarmSpaceGain { .. } => row(
            TriggerPhase::After,
            "after_turn_unused_farm_space_gain",
            &[WorkerPlaced],
        ),
        // D027 再教育: the post-renovation-turn swap offer rides the
        // after-worker snapshot diff.
        CardEffect::AfterTurnRetrainingSwapOffer => row(
            TriggerPhase::After,
            "after_turn_retraining_swap_offer",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. } => row(
            TriggerPhase::After,
            "after_worker_space_build_fences_replacement",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceBuildRooms { .. } => row(
            TriggerPhase::After,
            "after_worker_space_build_rooms",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceBuildStable { .. } => row(
            TriggerPhase::After,
            "after_worker_space_build_stable",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood { .. } => row(
            TriggerPhase::After,
            "after_worker_space_build_pasture_from_gained_wood",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceFamilyGrowth { .. } => row(
            TriggerPhase::After,
            "after_worker_space_family_growth",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. } => row(
            TriggerPhase::After,
            "after_worker_space_if_other_space_accumulation_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceImprovementAction { .. } => row(
            TriggerPhase::After,
            "after_worker_space_improvement_action",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceOptionalImprovementAction { .. } => row(
            TriggerPhase::After,
            "after_worker_space_optional_improvement_action",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePayFoodRepeatImprovementAction { .. } => row(
            TriggerPhase::After,
            "after_worker_space_pay_food_repeat_improvement_action",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. } => row(
            TriggerPhase::After,
            "after_worker_space_place_on_round_spaces",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. } => row(
            TriggerPhase::After,
            "after_worker_space_place_stone_build_fences",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceOptionalPlow { .. } => row(
            TriggerPhase::After,
            "after_worker_space_optional_plow",
            &[WorkerPlaced],
        ),
        // D112 若い農夫: the optional Sow follows the printed grain gain, so
        // it resolves in the Interrupt phase after the After-phase gains and
        // never competes with them for a simultaneous trigger order.
        CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. } => row(
            TriggerPhase::Interrupt,
            "after_worker_space_grant_sow_on_space",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceGrantRenovation { .. } => row(
            TriggerPhase::After,
            "after_worker_space_grant_renovation",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. } => row(
            TriggerPhase::After,
            "after_worker_space_place_wood_play_occupation",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePlowFields { .. } => row(
            TriggerPhase::After,
            "after_worker_space_plow_fields",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceSowOneField { .. } => row(
            TriggerPhase::After,
            "after_worker_space_sow_one_field",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpendAnimalExchange { .. } => row(
            TriggerPhase::After,
            "after_worker_spend_animal_exchange",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpendPlowField { .. } => row(
            TriggerPhase::After,
            "after_worker_spend_plow_field",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. } => row(
            TriggerPhase::After,
            "after_worker_unused_accumulation_at_least_gain",
            &[WorkerPlaced],
        ),
        CardEffect::AnimalHolding { .. } => row(TriggerPhase::Before, "animal_holding", &[]),
        CardEffect::Anytime(_) => row(TriggerPhase::After, "anytime", &[]),
        CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. } => row(
            TriggerPhase::Before,
            "before_bake_bread_gain_per_accumulation_worker",
            &[],
        ),
        CardEffect::BeforeBakeBreadOptionalExchange { .. } => row(
            TriggerPhase::Interrupt,
            "before_bake_bread_optional_exchange",
            &[BeforeBakeBread],
        ),
        CardEffect::BeforeBakeBuildMajorImprovement { .. } => row(
            TriggerPhase::Interrupt,
            "before_bake_build_major_improvement",
            &[BeforeBakeBread],
        ),
        // A097: replacement is offered by dispatch_before_work_step, not the generic scan.
        CardEffect::BeforeBakeBreadReplaceWithFreeOccupation => row(
            TriggerPhase::Interrupt,
            "before_bake_bread_replace_with_free_occupation",
            &[],
        ),
        CardEffect::BeforeBakeGainPerAccumulationWorker { .. } => row(
            TriggerPhase::Before,
            "before_bake_gain_per_accumulation_worker",
            &[BeforeBakeBread],
        ),
        CardEffect::BeforeBakeOptionalExchange { .. } => row(
            TriggerPhase::Before,
            "before_bake_optional_exchange",
            &[BeforeBakeBread],
        ),
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => row(
            TriggerPhase::After,
            "before_cooking_improvement_move_from_card",
            &[],
        ),
        CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => row(
            TriggerPhase::Before,
            "before_harvest_discard_field_grain_for_boars",
            &[],
        ),
        CardEffect::BeforeFinalHarvestCollectAllBoardGoods => row(
            TriggerPhase::After,
            "before_final_harvest_collect_all_board_goods",
            &[Harvest],
        ),
        CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. } => row(
            TriggerPhase::BeforeWorker,
            "before_worker_choice_and_gain_if_most_recent_round_card",
            &[WorkerPlaced],
        ),
        CardEffect::BeforeWorkerGainIfAccumulatedWood { .. } => row(
            TriggerPhase::BeforeWorker,
            "before_worker_gain_if_accumulated_wood",
            &[WorkerPlaced],
        ),
        CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. } => row(
            TriggerPhase::BeforeWorker,
            "before_worker_gain_if_most_recent_round_card",
            &[WorkerPlaced],
        ),
        CardEffect::BeforeWorkerGainIfRevealedInRounds { .. } => row(
            TriggerPhase::BeforeWorker,
            "before_worker_gain_if_revealed_in_rounds",
            &[WorkerPlaced],
        ),
        CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. } => row(
            TriggerPhase::After,
            "breeding_phase_start_gain_animal_if_unfenced_empty_stable",
            &[],
        ),
        CardEffect::BuildFenceFreeFromCard { .. } => {
            row(TriggerPhase::Replace, "build_fence_free_from_card", &[])
        }
        CardEffect::CardEmptyTrigger { .. } => row(TriggerPhase::After, "card_empty_trigger", &[]),
        CardEffect::CardThresholdTrigger { .. } => {
            row(TriggerPhase::After, "card_threshold_trigger", &[])
        }
        CardEffect::EndGameBonus { .. } => row(TriggerPhase::After, "end_game_bonus", &[]),
        CardEffect::EndGameScoreFromCard { .. } => {
            row(TriggerPhase::After, "end_game_score_from_card", &[])
        }
        CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. } => row(
            TriggerPhase::After,
            "end_of_work_phase_gain_if_owner_used_spaces",
            &[WorkPhaseEnd],
        ),
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. } => row(
            TriggerPhase::After,
            "end_of_work_phase_gain_if_spaces_occupied",
            &[WorkPhaseEnd],
        ),
        CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced { .. } => row(
            TriggerPhase::After,
            "end_of_work_phase_gain_if_farmyard_good_placed",
            &[WorkPhaseEnd],
        ),
        CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied { .. } => row(
            TriggerPhase::After,
            "end_of_work_phase_gain_if_spaces_unoccupied",
            &[WorkPhaseEnd],
        ),
        CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone { .. } => row(
            TriggerPhase::After,
            "end_of_work_phase_gain_if_owner_exactly_one_space_unoccupied_by_anyone",
            &[WorkPhaseEnd],
        ),
        CardEffect::EndScoringGainVegetablesByCardSets => row(
            TriggerPhase::After,
            "end_scoring_gain_vegetables_by_card_sets",
            &[],
        ),
        CardEffect::ReturningHomeGainIf { .. } => {
            row(TriggerPhase::After, "returning_home_gain_if", &[])
        }
        CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. } => row(
            TriggerPhase::After,
            "returning_home_gain_points_per_newborn_from_space",
            &[],
        ),
        CardEffect::ReturningHomeOptionalFamilyGrowth { .. } => row(
            TriggerPhase::After,
            "returning_home_optional_family_growth",
            &[],
        ),
        CardEffect::ReturningHomeCurator => row(TriggerPhase::After, "returning_home_curator", &[]),
        CardEffect::ReturningHomeOptionalPayment { .. } => {
            row(TriggerPhase::After, "returning_home_optional_payment", &[])
        }
        CardEffect::ReturningHomePaidFarmlandUse { .. } => {
            row(TriggerPhase::After, "returning_home_paid_farmland_use", &[])
        }
        // E023 Apiary: the optional one-field sow is owned by the
        // returning-home machinery (AfterReturningHome stage).
        CardEffect::ReturningHomeApiarySowOneField => row(
            TriggerPhase::After,
            "returning_home_apiary_sow_one_field",
            &[],
        ),
        CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied { .. } => row(
            TriggerPhase::After,
            "returning_home_free_farmland_use_if_owner_both_spaces_occupied",
            &[],
        ),
        CardEffect::ReturningHomeDiscardAllClayChoice { .. } => row(
            TriggerPhase::After,
            "returning_home_discard_all_clay_choice",
            &[],
        ),
        CardEffect::ReturningHomeReturnStableForMinorAction { .. } => row(
            TriggerPhase::After,
            "returning_home_return_stable_for_minor_action",
            &[],
        ),
        CardEffect::ReturningHomeCopyEffect { .. } => {
            row(TriggerPhase::After, "returning_home_copy_effect", &[])
        }
        CardEffect::ReturningHomeRelocateArchwayWorker => row(
            TriggerPhase::After,
            "returning_home_relocate_archway_worker",
            &[],
        ),
        CardEffect::ReturningHomeStrawHatRelocateOrFood => row(
            TriggerPhase::After,
            "returning_home_straw_hat_relocate_or_food",
            &[],
        ),
        CardEffect::ExchangeCardCounterForBoarOnCard { .. } => row(
            TriggerPhase::After,
            "exchange_card_counter_for_boar_on_card",
            &[],
        ),
        CardEffect::FeedingPhaseGainFromCard { .. } => {
            row(TriggerPhase::After, "feeding_phase_gain_from_card", &[])
        }
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => row(
            TriggerPhase::After,
            "feeding_phase_gain_per_card_counter",
            &[],
        ),
        CardEffect::FreePlayRoundOneLaborStart => row(
            TriggerPhase::Before,
            "free_play_round_one_labor_start",
            &[CardPlayed],
        ),
        CardEffect::GrantActionAfterSpace { .. } => row(
            TriggerPhase::After,
            "grant_action_after_space",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. } => row(
            TriggerPhase::After,
            "after_worker_grant_sow_if_farmyard_spaces_converted",
            &[WorkerPlaced],
        ),
        CardEffect::GrowFamilyNoRoom => row(TriggerPhase::After, "grow_family_no_room", &[]),
        CardEffect::HarvestBreedingOptionalBuy { .. } => row(
            TriggerPhase::After,
            "harvest_breeding_optional_buy",
            &[CardPlayed],
        ),
        CardEffect::HarvestFeedingGain { .. } => {
            row(TriggerPhase::After, "harvest_feeding_gain", &[])
        }
        CardEffect::HarvestFeedingBakeBread => {
            row(TriggerPhase::After, "harvest_feeding_bake_bread", &[])
        }
        CardEffect::HarvestFeedingOptionalExchange { .. } => row(
            TriggerPhase::After,
            "harvest_feeding_optional_exchange",
            &[],
        ),
        CardEffect::HarvestFieldBonusExchange { .. } => row(
            TriggerPhase::Interrupt,
            "harvest_field_bonus_exchange",
            &[Harvest],
        ),
        CardEffect::HarvestFieldGain { .. } => {
            row(TriggerPhase::After, "harvest_field_gain", &[Harvest])
        }
        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => row(
            TriggerPhase::After,
            "harvest_field_gain_if_grain_harvested_at_least",
            &[Harvest],
        ),
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => row(
            TriggerPhase::After,
            "harvest_field_gain_if_no_minor_played",
            &[Harvest],
        ),
        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => row(
            TriggerPhase::After,
            "harvest_field_points_if_farmyard_full",
            &[Harvest],
        ),
        CardEffect::HarvestFieldOptionalAddCrop { .. } => row(
            TriggerPhase::Interrupt,
            "harvest_field_optional_add_crop",
            &[Harvest],
        ),
        CardEffect::HarvestFieldOptionalExchange { .. } => row(
            TriggerPhase::Interrupt,
            "harvest_field_optional_exchange",
            &[Harvest],
        ),
        CardEffect::HarvestFinalBonusExchange { .. } => row(
            TriggerPhase::Before,
            "harvest_final_bonus_exchange",
            &[CardPlayed],
        ),
        CardEffect::LazybonesReserveStables { .. } => row(
            TriggerPhase::After,
            "lazybones_reserve_stables",
            &[WorkerPlaced],
        ),
        CardEffect::HarvestStartBuyAnimalPerPasture { .. } => row(
            TriggerPhase::After,
            "harvest_start_buy_animal_per_pasture",
            &[Harvest],
        ),
        CardEffect::HarvestStartGain { .. } => {
            row(TriggerPhase::After, "harvest_start_gain", &[Harvest])
        }
        CardEffect::HarvestStartGainAnimalByFencedStables => row(
            TriggerPhase::After,
            "harvest_start_gain_animal_by_fenced_stables",
            &[Harvest],
        ),
        CardEffect::HarvestStartGainIfFields { .. } => row(
            TriggerPhase::After,
            "harvest_start_gain_if_fields",
            &[Harvest],
        ),
        CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex => row(
            TriggerPhase::After,
            "harvest_start_gain_bonus_point_if_grain_fields_at_least_harvest_index",
            &[Harvest],
        ),
        CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. } => row(
            TriggerPhase::After,
            "harvest_start_take_unbuilt_fences_and_build",
            &[Harvest],
        ),
        CardEffect::MajorImprovementFreeFromCard { .. } => {
            row(TriggerPhase::After, "major_improvement_free_from_card", &[])
        }
        CardEffect::MoveAllCardCounterToSupply { .. } => {
            row(TriggerPhase::After, "move_all_card_counter_to_supply", &[])
        }
        CardEffect::NonHarvestRoundEndBakeBread => row(
            TriggerPhase::After,
            "non_harvest_round_end_bake_bread",
            &[RoundEnd],
        ),
        CardEffect::NonHarvestRoundEndChooseExchange { .. } => row(
            TriggerPhase::After,
            "non_harvest_round_end_choose_exchange",
            &[RoundEnd],
        ),
        CardEffect::NonHarvestRoundEndFoodDebt => row(
            TriggerPhase::After,
            "non_harvest_round_end_food_debt",
            &[RoundEnd],
        ),
        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => row(
            TriggerPhase::After,
            "non_harvest_round_end_take_vegetable_from_field_exchange",
            &[RoundEnd],
        ),
        CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => row(
            TriggerPhase::After,
            "non_harvest_round_end_move_field_vegetable_to_supply",
            &[RoundEnd],
        ),
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => row(
            TriggerPhase::After,
            "on_any_player_building_resource_converter_played",
            &[CardPlayed],
        ),
        CardEffect::OnPlayAddGoodToSingleRemainingFields => row(
            TriggerPhase::Before,
            "on_play_add_good_to_single_remaining_fields",
            &[CardPlayed],
        ),
        CardEffect::OnPlayAddStoneToEmptyFields { .. } => row(
            TriggerPhase::Before,
            "on_play_add_stone_to_empty_fields",
            &[CardPlayed],
        ),
        CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => row(
            TriggerPhase::Before,
            "on_play_barter_building_resources_for_animals",
            &[CardPlayed],
        ),
        // E094 預言者: the granted fence action resolves inside the play's
        // Before chain, after the card's mandatory renovation half.
        CardEffect::OnPlayBuildFences => {
            row(TriggerPhase::Before, "on_play_build_fences", &[CardPlayed])
        }
        // C072 収穫祭計画: the immediate field phase + granted improvement
        // action resolve inside the play's Before chain (owned by
        // `dispatch_play`'s dedicated scan).
        CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => row(
            TriggerPhase::Before,
            "on_play_run_field_phase_then_grant_major_or_minor_improvement",
            &[CardPlayed],
        ),
        CardEffect::OnPlayRunFieldPhaseOnlyOwner => row(
            TriggerPhase::Before,
            "on_play_run_field_phase_only_owner",
            &[CardPlayed],
        ),
        CardEffect::OnPlayBuildFireplace => row(
            TriggerPhase::After,
            "on_play_build_fireplace",
            &[CardPlayed],
        ),
        // A027 窯置き場: the granted fixed-cost oven build resolves after the
        // card's resource gains in the selectable After chain so the Web can
        // pause for the optional oven choice; headless callers keep the
        // deterministic first-payable selection.
        CardEffect::OnPlayBuildMajorImprovement { .. } => row(
            TriggerPhase::After,
            "on_play_build_major_improvement",
            &[CardPlayed],
        ),
        CardEffect::OnPlayBuildPasture { .. } => {
            row(TriggerPhase::Before, "on_play_build_pasture", &[CardPlayed])
        }
        CardEffect::OnPlayBuildStable { .. } => {
            row(TriggerPhase::Before, "on_play_build_stable", &[CardPlayed])
        }
        CardEffect::OnPlayBuyAnimalWithFood { .. } => row(
            TriggerPhase::Before,
            "on_play_buy_animal_with_food",
            &[CardPlayed],
        ),
        CardEffect::OnPlayCarriageTrip => {
            row(TriggerPhase::After, "on_play_carriage_trip", &[CardPlayed])
        }
        CardEffect::OnPlayChoiceGain { .. } => {
            row(TriggerPhase::Before, "on_play_choice_gain", &[CardPlayed])
        }
        CardEffect::OnPlayChoiceAndBonusGain { .. } => row(
            TriggerPhase::Before,
            "on_play_choice_and_bonus_gain",
            &[CardPlayed],
        ),
        CardEffect::OnPlayEachPlayerChooseGain { .. } => row(
            TriggerPhase::Before,
            "on_play_each_player_choose_gain",
            &[CardPlayed],
        ),
        CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => row(
            TriggerPhase::Before,
            "on_play_choose_animal_double_if_round_at_most",
            &[CardPlayed],
        ),
        // E097: the offer is created by `dispatch_play`'s dedicated E097
        // branch after the Before phase; the generic Before scan no-ops it.
        CardEffect::OnPlayBeneficiaryPlay => row(
            TriggerPhase::Before,
            "on_play_beneficiary_play",
            &[CardPlayed],
        ),
        CardEffect::OnPlayDiscardGrainFieldForWood { .. } => row(
            TriggerPhase::Before,
            "on_play_discard_grain_field_for_wood",
            &[CardPlayed],
        ),
        CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. } => row(
            TriggerPhase::Before,
            "on_play_double_chosen_supply_if_round_at_most",
            &[CardPlayed],
        ),
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => row(
            TriggerPhase::Before,
            "on_play_draw_play_or_pass_occupation",
            &[CardPlayed],
        ),
        CardEffect::OnPlayExchange { .. } => {
            row(TriggerPhase::Before, "on_play_exchange", &[CardPlayed])
        }
        CardEffect::OnPlayExchangeAnimal { .. } => row(
            TriggerPhase::Before,
            "on_play_exchange_animal",
            &[CardPlayed],
        ),
        CardEffect::OnPlayExchangeGain { .. } => {
            row(TriggerPhase::Before, "on_play_exchange_gain", &[CardPlayed])
        }
        CardEffect::OnPlayExchangeUpTo { .. } => row(
            TriggerPhase::Before,
            "on_play_exchange_up_to",
            &[CardPlayed],
        ),
        CardEffect::OnPlayFirstOccupationImprovementBonus => row(
            TriggerPhase::Before,
            "on_play_first_occupation_improvement_bonus",
            &[CardPlayed],
        ),
        CardEffect::OnPlayFurrows => row(TriggerPhase::After, "on_play_furrows", &[CardPlayed]),
        CardEffect::OnPlayGain { .. } => row(TriggerPhase::Before, "on_play_gain", &[CardPlayed]),
        CardEffect::OnPlayGainBegging { .. } => {
            row(TriggerPhase::Before, "on_play_gain_begging", &[CardPlayed])
        }
        CardEffect::OnPlayBakeBread => {
            row(TriggerPhase::Before, "on_play_bake_bread", &[CardPlayed])
        }
        CardEffect::OnPlayGainAmountEqualRound { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_amount_equal_round",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainAnimal { .. } => {
            row(TriggerPhase::Before, "on_play_gain_animal", &[CardPlayed])
        }
        CardEffect::OnPlayGainByAnimalTiers { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_by_animal_tiers",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainByEmptyFields { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_by_empty_fields",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainByHandOccupationCount { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_by_hand_occupation_count",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainByRemainingRounds { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_by_remaining_rounds",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainBySpace { .. } => {
            row(TriggerPhase::Before, "on_play_gain_by_space", &[CardPlayed])
        }
        CardEffect::OnPlayGainChoice { .. } => {
            row(TriggerPhase::After, "on_play_gain_choice", &[CardPlayed])
        }
        CardEffect::OnPlayGainEachOtherPlayer { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_each_other_player",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainEachWithAtLeast { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_each_with_at_least",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_if_harvests_equal_occupations",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainIfHouse { .. } => {
            row(TriggerPhase::Before, "on_play_gain_if_house", &[CardPlayed])
        }
        CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_if_only_owner_with_rooms",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainIfPlayerCount { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_if_player_count",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainIfRemainingRounds { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_if_remaining_rounds",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainIfRoomCount { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_if_room_count",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainIfRound { .. } => {
            row(TriggerPhase::Before, "on_play_gain_if_round", &[CardPlayed])
        }
        CardEffect::OnPlayGainInRounds { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_in_rounds",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_or_exchange_animal",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainPerCompletedRoundDiv { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_per_completed_round_div",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainPerCount { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_per_count",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_per_improvement_played",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_per_matching_improvement",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_per_other_occupation_if_first_own",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainPerRemainingRound { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_per_remaining_round",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainPerStored { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_per_stored",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainWoodPerAccumulationSpace => row(
            TriggerPhase::Before,
            "on_play_gain_wood_per_accumulation_space",
            &[CardPlayed],
        ),
        CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople => row(
            TriggerPhase::Before,
            "on_play_gain_wood_per_room_plus_extra_if_rooms_exceed_people",
            &[CardPlayed],
        ),
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => row(
            TriggerPhase::Replace,
            "on_play_occupation_gain_all_from_card",
            &[],
        ),
        CardEffect::OnPlayPayAlternativeCost { .. } => row(
            TriggerPhase::Before,
            "on_play_pay_alternative_cost",
            &[CardPlayed],
        ),
        CardEffect::OnPlayPlaceAlternatingPayloads { .. } => row(
            TriggerPhase::Before,
            "on_play_place_alternating_payloads",
            &[CardPlayed],
        ),
        CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => row(
            TriggerPhase::Before,
            "on_play_place_grain_by_paid_material",
            &[CardPlayed],
        ),
        CardEffect::OnPlayPlaceFencesOnCard { .. } => {
            row(TriggerPhase::Before, "on_play_place_fences_on_card", &[])
        }
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => row(
            TriggerPhase::Before,
            "on_play_place_field_tiles_on_card",
            &[],
        ),
        CardEffect::OnPlayPlaceFoodOnChosenFutureRound => row(
            TriggerPhase::Before,
            "on_play_place_food_on_chosen_future_round",
            &[CardPlayed],
        ),
        CardEffect::OnPlayPlaceOnCard { .. } => {
            row(TriggerPhase::Before, "on_play_place_on_card", &[])
        }
        CardEffect::OnPlayPlaceOnRoundSpaces { .. } => row(
            TriggerPhase::Before,
            "on_play_place_on_round_spaces",
            &[CardPlayed],
        ),
        CardEffect::OnPlayPlowField { .. } => {
            row(TriggerPhase::Before, "on_play_plow_field", &[CardPlayed])
        }
        CardEffect::OnPlayPlowUpTo { .. } => {
            row(TriggerPhase::Before, "on_play_plow_up_to", &[CardPlayed])
        }
        CardEffect::OnPlayImmediateAction { .. } => row(
            TriggerPhase::Before,
            "on_play_immediate_action",
            &[CardPlayed],
        ),
        CardEffect::OnPlayPlowZigzagField => row(
            TriggerPhase::Before,
            "on_play_plow_zigzag_field",
            &[CardPlayed],
        ),
        CardEffect::OnPlayRebuildPasturesWithFreeFences { .. } => row(
            TriggerPhase::Before,
            "on_play_rebuild_pastures_with_free_fences",
            &[CardPlayed],
        ),
        CardEffect::OnPlayRenovate { .. } => {
            row(TriggerPhase::Before, "on_play_renovate", &[CardPlayed])
        }
        CardEffect::OnPlayReturnStablesForGood { .. } => row(
            TriggerPhase::Before,
            "on_play_return_stables_for_good",
            &[CardPlayed],
        ),
        CardEffect::OnPlayReturnWorkerFromSpace { .. } => row(
            TriggerPhase::Before,
            "on_play_return_worker_from_space",
            &[CardPlayed],
        ),
        CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn => row(
            TriggerPhase::Before,
            "on_play_move_first_person_to_card_and_extra_turn",
            &[CardPlayed],
        ),
        CardEffect::OnPlayScheduleNonWoodHouse { .. } => row(
            TriggerPhase::Before,
            "on_play_schedule_non_wood_house",
            &[CardPlayed],
        ),
        CardEffect::OnPlaySiteManagerPurchase => row(
            TriggerPhase::After,
            "on_play_site_manager_purchase",
            &[CardPlayed],
        ),
        CardEffect::OnPlaySowCrop { .. } => {
            row(TriggerPhase::Before, "on_play_sow_crop", &[CardPlayed])
        }
        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. } => row(
            TriggerPhase::Before,
            "on_play_take_distinct_building_resources_from_accumulations",
            &[CardPlayed],
        ),
        CardEffect::OnPlayUnstartedStageBonus => row(
            TriggerPhase::Before,
            "on_play_unstarted_stage_bonus",
            &[CardPlayed],
        ),
        CardEffect::OpenAirFarmer => row(TriggerPhase::Before, "open_air_farmer", &[CardPlayed]),
        CardEffect::OtherPlayerInterruptCard { .. } => row(
            TriggerPhase::After,
            "other_player_interrupt_card",
            &[WorkerPlaced],
        ),
        CardEffect::OtherPlayerReactionCard { .. } => row(
            TriggerPhase::After,
            "other_player_reaction_card",
            &[WorkerPlaced],
        ),
        CardEffect::Passive { rule } => {
            let (phase, kinds) = passive_trigger(rule);
            row(phase, "passive", kinds)
        }
        #[cfg(test)]
        CardEffect::PendingProbe { .. } => row(TriggerPhase::Interrupt, "pending_probe", &[]),
        CardEffect::PlaceClayOnUnusedFarmyard => row(
            TriggerPhase::Before,
            "place_clay_on_unused_farmyard",
            &[CardPlayed],
        ),
        CardEffect::PlayCostPerFamilyMember { .. } => {
            row(TriggerPhase::Before, "play_cost_per_family_member", &[])
        }
        CardEffect::PlowField { trigger, .. } => {
            let (phase, kinds) = plow_trigger(trigger);
            row(phase, "plow_field", kinds)
        }
        CardEffect::PostPlayPassLeft => {
            row(TriggerPhase::Before, "post_play_pass_left", &[CardPlayed])
        }
        CardEffect::Prerequisite { .. } => row(TriggerPhase::Replace, "prerequisite", &[]),
        CardEffect::ReplantLastCropAfterHarvest => row(
            TriggerPhase::After,
            "replant_last_crop_after_harvest",
            &[Harvest],
        ),
        CardEffect::RoundEndGainFromVegetables { .. } => row(
            TriggerPhase::After,
            "round_end_gain_from_vegetables",
            &[RoundEnd],
        ),
        CardEffect::RoundEndGainIfBoardWoodEmpty { .. } => row(
            TriggerPhase::After,
            "round_end_gain_if_board_wood_empty",
            &[RoundEnd],
        ),
        CardEffect::SkipNextHarvest => {
            row(TriggerPhase::Before, "skip_next_harvest", &[CardPlayed])
        }
        CardEffect::NextHarvestFamilyGrowthWithRoom => row(
            TriggerPhase::Before,
            "next_harvest_family_growth_with_room",
            &[CardPlayed],
        ),
        CardEffect::SowYieldDelta { .. } => {
            row(TriggerPhase::Before, "sow_yield_delta", &[CardPlayed])
        }
        CardEffect::SpecialBreed { .. } => row(TriggerPhase::After, "special_breed", &[RoundEnd]),
        CardEffect::StableFertilizerExtraHarvest => row(
            TriggerPhase::Interrupt,
            "stable_fertilizer_extra_harvest",
            &[Harvest],
        ),
        CardEffect::StartRoundBuildStableIfStoneHouse { .. } => row(
            TriggerPhase::After,
            "start_round_build_stable_if_stone_house",
            &[RoundStart],
        ),
        CardEffect::StartRoundBuildFencesIfStoneHouse { .. } => row(
            TriggerPhase::After,
            "start_round_build_fences_if_stone_house",
            &[RoundStart],
        ),
        CardEffect::StartRoundBuyCropsIfHarvestRound { .. } => row(
            TriggerPhase::After,
            "start_round_buy_crops_if_harvest_round",
            &[RoundStart],
        ),
        CardEffect::StartRoundBuyGoodForFamilyFood { .. } => row(
            TriggerPhase::After,
            "start_round_buy_good_for_family_food",
            &[RoundStart],
        ),
        CardEffect::StartRoundCardChoice { .. } => {
            row(TriggerPhase::After, "start_round_card_choice", &[])
        }
        CardEffect::StartRoundChooseExchange { .. } => row(
            TriggerPhase::After,
            "start_round_choose_exchange",
            &[RoundStart],
        ),
        CardEffect::StartRoundChooseGainIfStoneHouse { .. } => row(
            TriggerPhase::After,
            "start_round_choose_gain_if_stone_house",
            &[RoundStart],
        ),
        CardEffect::StartRoundCollectOwnRoundSpace => row(
            TriggerPhase::After,
            "start_round_collect_own_round_space",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_more_building_resources_than_all",
            &[RoundStart],
        ),
        CardEffect::StartRoundCopyUnusedRoundSpace { .. } => row(
            TriggerPhase::After,
            "start_round_copy_unused_round_space",
            &[RoundStart],
        ),
        CardEffect::StartRoundExchangeForFoodAndPoints { .. } => row(
            TriggerPhase::After,
            "start_round_exchange_for_food_and_points",
            &[RoundStart],
        ),
        CardEffect::StartRoundGain { .. } => {
            row(TriggerPhase::After, "start_round_gain", &[RoundStart])
        }
        // The E056 Roman Pot instance fires at WorkPhaseStart; preserve
        // RoundStart for other definitions using this existing effect.
        CardEffect::StartRoundGainFromCard { .. } => row(
            TriggerPhase::After,
            "start_round_gain_from_card",
            &[RoundStart, WorkPhaseStart],
        ),
        CardEffect::StartRoundGainAccumulationDifference { .. } => row(
            TriggerPhase::After,
            "start_round_gain_accumulation_difference",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfAccumulationAtLeast { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_accumulation_at_least",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfAccumulationGrew { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_accumulation_grew",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfFamilyAndRooms { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_family_and_rooms",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_food_at_least_round",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_goods_on_round_spaces",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfLessonsOccupants { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_lessons_occupants",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_no_harvest_and_animals",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfNoMinorPlayed { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_no_minor_played",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfReedBedReceivedReed { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_reed_bed_received_reed",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfStoneSpaceRevealed { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_stone_space_revealed",
            &[RoundStart],
        ),
        CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed => row(
            TriggerPhase::After,
            "start_round_family_growth_if_stone_space_revealed",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse { .. } => row(
            TriggerPhase::After,
            "start_round_gain_animal_per_unoccupied_room_by_house",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainIfStoneStock { .. } => row(
            TriggerPhase::After,
            "start_round_gain_if_stone_stock",
            &[RoundStart],
        ),
        CardEffect::StartRoundGainInRounds { .. } => row(
            TriggerPhase::After,
            "start_round_gain_in_rounds",
            &[RoundStart],
        ),
        CardEffect::BeforeWorkerSpaceBuildFences { .. } => row(
            TriggerPhase::Before,
            "before_worker_space_build_fences",
            &[],
        ),
        CardEffect::StartRoundMoveAllFromCardInRounds { .. } => row(
            TriggerPhase::After,
            "start_round_move_all_from_card_in_rounds",
            &[RoundStart],
        ),
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => row(
            TriggerPhase::After,
            "start_round_place_food_on_next_round_spaces",
            &[RoundStart],
        ),
        CardEffect::StartRoundPlayCardIfStoneHouse { .. } => row(
            TriggerPhase::After,
            "start_round_play_card_if_stone_house",
            &[RoundStart],
        ),
        CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. } => row(
            TriggerPhase::After,
            "returning_home_play_occupation_if_lessons_empty",
            &[],
        ),
        CardEffect::HarvestStartFreeOccupation => {
            row(TriggerPhase::After, "harvest_start_free_occupation", &[])
        }
        CardEffect::HarvestStartOptionalFamilyGrowth { .. } => row(
            TriggerPhase::After,
            "harvest_start_optional_family_growth",
            &[],
        ),
        CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied { .. } => row(
            TriggerPhase::After,
            "returning_home_free_occupation_if_both_spaces_occupied",
            &[],
        ),
        // D150 信仰深い配偶者: resolved by the engine's inline post-work hook;
        // the registry still indexes it under WorkerPlaced so the generic
        // after-worker scan reaches the card.
        CardEffect::ReturnFirstPersonOnSecondFamilyGrowth => row(
            TriggerPhase::After,
            "return_first_person_on_second_family_growth",
            &[WorkerPlaced],
        ),
        // D094 恐妻家 (Henpecked Husband): same shape as D150 but tied to the
        // Build Rooms action space; resolved by the inline post-work hook.
        CardEffect::ReturnFirstPersonOnSecondBuildRoom => row(
            TriggerPhase::After,
            "return_first_person_on_second_build_room",
            &[WorkerPlaced],
        ),
        CardEffect::StartRoundPlowFieldIfHouse { .. } => row(
            TriggerPhase::After,
            "start_round_plow_field_if_house",
            &[RoundStart],
        ),
        CardEffect::StockProtectorFencing { .. } => row(
            TriggerPhase::After,
            "stock_protector_fencing",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerMoveSamePersonToOtherSpace { .. } => row(
            TriggerPhase::After,
            "after_worker_move_same_person_to_other_space",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerMoveSamePersonToChoiceSpace { .. } => row(
            TriggerPhase::After,
            "after_worker_move_same_person_to_choice_space",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceExtraPlacementAnySpace { .. } => row(
            TriggerPhase::After,
            "after_worker_space_extra_placement_any_space",
            &[WorkerPlaced],
        ),
        CardEffect::WorkPhaseStartGain { .. } => row(
            TriggerPhase::After,
            "work_phase_start_gain",
            &[WorkPhaseStart],
        ),
        CardEffect::WorkPhaseStartGainPointsIfResources { .. } => row(
            TriggerPhase::After,
            "work_phase_start_gain_points_if_resources",
            &[WorkPhaseStart],
        ),
        CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => row(
            TriggerPhase::After,
            "after_worker_gain_per_building_resource_taken",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerOptionalDiscardForBuildingResource { .. } => row(
            TriggerPhase::After,
            "after_worker_optional_discard_for_building_resource",
            &[WorkerPlaced],
        ),
        CardEffect::CardStackLoad { .. } => {
            row(TriggerPhase::Before, "card_stack_load", &[CardPlayed])
        }
        CardEffect::CardStackLoadMultiset { .. } => row(
            TriggerPhase::Before,
            "card_stack_load_multiset",
            &[CardPlayed],
        ),
        CardEffect::AfterAnyTakeGainFromCardStack { .. } => row(
            TriggerPhase::After,
            "after_any_take_gain_from_card_stack",
            &[WorkerPlaced],
        ),
        CardEffect::AfterAnyTakeAccumulationCountGain { .. } => row(
            TriggerPhase::After,
            "after_any_take_accumulation_count_gain",
            &[WorkerPlaced],
        ),
        CardEffect::HarvestFeedingGainIfHouse { .. } => {
            row(TriggerPhase::After, "harvest_feeding_gain_if_house", &[])
        }
        CardEffect::HarvestStartBasketCarrierPurchase { .. } => row(
            TriggerPhase::After,
            "harvest_start_basket_carrier_purchase",
            &[],
        ),
        CardEffect::OnPlayGainByMajorImprovementsThresholds { .. } => row(
            TriggerPhase::Before,
            "on_play_gain_by_major_improvements_thresholds",
            &[CardPlayed],
        ),
        CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. } => row(
            TriggerPhase::Before,
            "on_play_register_board_space_occ_payment",
            &[CardPlayed],
        ),
        CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. } => row(
            TriggerPhase::Before,
            "on_play_add_animal_to_space_and_gain_per_space_animal",
            &[CardPlayed],
        ),
        CardEffect::BeforeFinalHarvestTakeBoardBuildingResources => row(
            TriggerPhase::Before,
            "before_final_harvest_take_board_building_resources",
            &[Harvest],
        ),
        CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace => row(
            TriggerPhase::After,
            "work_phase_start_take_building_material_from_rich_space",
            &[WorkPhaseStart],
        ),
        CardEffect::StartRoundPlaceFoodAndPlayMinor { .. } => row(
            TriggerPhase::After,
            "start_round_place_food_and_play_minor",
            &[RoundStart],
        ),
        CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. } => row(
            TriggerPhase::After,
            "after_worker_space_return_or_place_exchange",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. } => row(
            TriggerPhase::After,
            "after_worker_space_place_on_other_and_extra_worker",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpaceExtraAccumulationPlacement { .. } => row(
            TriggerPhase::After,
            "after_worker_space_extra_accumulation_placement",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePlacePersonOnCardForResources { .. } => row(
            TriggerPhase::After,
            "after_worker_space_place_person_on_card_for_resources",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. } => row(
            TriggerPhase::After,
            "after_worker_space_place_and_build_fences",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. } => row(
            TriggerPhase::After,
            "after_worker_forest_return_to_play_free_occ",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerSpacePlayOccupationIfLessonsOccupied { .. } => row(
            TriggerPhase::After,
            "after_worker_space_play_occupation_if_lessons_occupied",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. } => row(
            TriggerPhase::After,
            "after_worker_any_space_take_building_material",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerPairTakeOther { .. } => row(
            TriggerPhase::After,
            "after_worker_pair_take_other",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. } => row(
            TriggerPhase::After,
            "after_worker_animal_space_leave_one",
            &[WorkerPlaced],
        ),
        CardEffect::AfterWorkerPairMoveFoodGainCattle { .. } => row(
            TriggerPhase::After,
            "after_worker_pair_move_food_gain_cattle",
            &[WorkerPlaced],
        ),
        CardEffect::OnPlayPayAnimal { .. } => {
            row(TriggerPhase::Before, "on_play_pay_animal", &[CardPlayed])
        }
        CardEffect::PlayCost { .. } => row(TriggerPhase::Replace, "play_cost", &[]),
        CardEffect::AllPlayerEndGameBonus { .. } => {
            row(TriggerPhase::Before, "all_player_end_game_bonus", &[])
        }
        CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. } => row(
            TriggerPhase::Before,
            "on_play_unstarted_rounds_wood_and_fence",
            &[CardPlayed],
        ),
        CardEffect::CardActionSpace { .. } => {
            row(TriggerPhase::After, "card_action_space", &[CardPlayed])
        }
        CardEffect::HardCluster2Card { .. } => {
            row(TriggerPhase::After, "hard_cluster2_card", &[CardPlayed])
        }
        CardEffect::SpendResource { trigger, .. } => row(
            TriggerPhase::After,
            "spend_resource",
            spend_resource_events(trigger),
        ),
        CardEffect::WorkPhaseStartOptionalExchange { .. } => row(
            TriggerPhase::After,
            "work_phase_start_optional_exchange",
            &[WorkPhaseStart],
        ),
        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => row(
            TriggerPhase::After,
            "work_phase_start_take_from_accumulation_threshold",
            &[WorkPhaseStart],
        ),
        // E026 日時計: end-of-work-phase sow offer, After phase of
        // `EventKind::WorkPhaseEnd`. Tag kept from PR #919's
        // end-of-work-phase trigger chapter.
        CardEffect::WorkPhaseEndOfferSow { .. } => {
            row(TriggerPhase::After, "work_phase_end_offer", &[WorkPhaseEnd])
        }
        // E085 皮なめし職人 (Master Tanner): convert animal to food triggers
        CardEffect::ConvertAnimalToFoodBoar => {
            row(TriggerPhase::After, "convert_animal_to_food_boar", &[])
        }
        CardEffect::ConvertAnimalToFoodCattle => {
            row(TriggerPhase::After, "convert_animal_to_food_cattle", &[])
        }
        // E085 皮なめし職人: check if card becomes a room
        CardEffect::CheckCardBecomesRoom => {
            row(TriggerPhase::After, "check_card_becomes_room", &[])
        }
        // E142 密輸業者 (Smuggler): harvest feeding exchange
        CardEffect::HarvestFeedingExchange => {
            row(TriggerPhase::After, "harvest_feeding_exchange", &[])
        }
        // D076 生活保護 (Social Benefits): immediate post-feeding relief
        CardEffect::HarvestFeedingEndGainIfNoFood { .. } => row(
            TriggerPhase::After,
            "harvest_feeding_end_gain_if_no_food",
            &[],
        ),
        // D074 Royal Wood: end-of-turn wood rebate (after-worker snapshot).
        CardEffect::AfterTurnWoodPaidRefund { .. } => row(
            TriggerPhase::After,
            "after_turn_wood_paid_refund",
            &[WorkerPlaced],
        ),
        // A048 削り馬 (Shaving Horse): post-deposit wood threshold exchange
        CardEffect::AfterWoodDepositThresholdExchange => row(
            TriggerPhase::After,
            "after_wood_deposit_threshold_exchange",
            &[WorkerPlaced],
        ),
        // C146 工房の助手 (Workshop Assistant): on play, place one distinct
        // building-resource pair from the general supply per improvement.
        CardEffect::OnPlayPlaceResourcePairsOnImprovements => row(
            TriggerPhase::Before,
            "on_play_place_resource_pairs_on_improvements",
            &[CardPlayed],
        ),
        // C146: after another player's renovation, optionally reclaim one
        // placed pair into the owner's supply.
        CardEffect::AfterOtherPlayerRenovationClaimPlacedPair => row(
            TriggerPhase::After,
            "after_other_player_renovation_claim_placed_pair",
            &[ClayConstruction],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_play_gains_are_before() {
        let effect = CardEffect::OnPlayGain {
            good: crate::model::Good::Wood,
            amount: 1,
        };
        let m = meta(&effect);
        assert_eq!(m.phase, TriggerPhase::Before);
        assert_eq!(m.tag, "on_play_gain");
    }

    #[test]
    fn plow_field_reads_the_trigger() {
        let effect = CardEffect::PlowField {
            trigger: PlowFieldTrigger::AfterMinorFromHand,
            amount: 1,
            optional: false,
            once_per_game: false,
            cost: None,
        };
        let m = meta(&effect);
        assert_eq!(m.phase, TriggerPhase::After);
        assert_eq!(m.tag, "plow_field");
    }

    #[test]
    fn passive_rule_decides_the_phase() {
        assert_eq!(
            passive_phase(&PassiveRule::SpecialFoodFirstAccumulationLivestock),
            TriggerPhase::After
        );
        assert_eq!(
            passive_phase(&PassiveRule::HousingSpace(1)),
            TriggerPhase::Before
        );
        let effect = CardEffect::Passive {
            rule: PassiveRule::HousingSpace(1),
        };
        assert_eq!(meta(&effect).tag, "passive");
    }

    #[test]
    fn plow_field_trigger_decides_the_phase() {
        assert_eq!(
            plow_trigger(&PlowFieldTrigger::OnPlay).0,
            TriggerPhase::Before
        );
        assert_eq!(
            plow_trigger(&PlowFieldTrigger::AfterMinorFromHand).0,
            TriggerPhase::After
        );
    }

    #[test]
    fn every_verified_preset_effect_has_a_snake_case_tag() {
        let set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        let mut checked = 0usize;
        for definition in &set.definitions {
            for effect in &definition.effects {
                let m = meta(effect);
                assert!(!m.tag.is_empty(), "empty tag for {effect:?}");
                assert_eq!(
                    m.tag,
                    m.tag.to_ascii_lowercase(),
                    "tag must be snake_case: {}",
                    m.tag
                );
                assert!(!m.phase.as_str().is_empty());
                checked += 1;
            }
        }
        assert!(
            checked > 50,
            "expected a broad preset, saw {checked} effects"
        );
    }
}
