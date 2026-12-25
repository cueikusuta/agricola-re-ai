//! Single source of truth for the per-variant facts about [`CardEffect`].
//!
//! Issue #2117 (C1): the trigger phase used by the dispatch scan
//! (`card_events::effect_phase`) and the public tag exposed by
//! `CardEffect::public_tag` were two separate ~280-arm matches over the same
//! enum, so adding a variant meant updating two places and forgetting one was
//! only caught by the compiler in one of them.  Both now read this table.
//!
//! The two nested classifications that depend on the payload stay functions:
//! [`passive_phase`] (which `PassiveRule` changes the phase) and the private
//! `plow_phase` (which `PlowFieldTrigger` does).
//!
//! Nothing serialized changed: [`TriggerPhase`] moved module but keeps its
//! derives and its `snake_case` representation, and it is re-exported from
//! `crate::card_events` under the same path.  The table is frozen by
//! `data/card-effect-meta.json` and `tests/test_card_effect_meta.py`; changing a
//! row is therefore a reviewable diff.

use crate::cards::{CardEffect, PassiveRule, PlowFieldTrigger};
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

/// The two per-variant facts the dispatch layer and the UI need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectMeta {
    pub phase: TriggerPhase,
    pub tag: &'static str,
}

impl EffectMeta {
    pub const fn new(phase: TriggerPhase, tag: &'static str) -> Self {
        Self { phase, tag }
    }
}

/// Phase of a [`PassiveRule`].  Passive effects are continuous, so they are
/// `Before` (no choice to make), except the rule that must fire after the
/// harvest to reorder food.
pub fn passive_phase(rule: &PassiveRule) -> TriggerPhase {
    match rule {
        PassiveRule::SpecialFoodFirstAccumulationLivestock => TriggerPhase::After,
        _ => TriggerPhase::Before,
    }
}

/// Phase of a [`PlowFieldTrigger`].
fn plow_phase(trigger: &PlowFieldTrigger) -> TriggerPhase {
    match trigger {
        PlowFieldTrigger::OnPlay => TriggerPhase::Before,
        PlowFieldTrigger::AfterMinorFromHand
        | PlowFieldTrigger::AfterWorkerSpaces { .. }
        | PlowFieldTrigger::AfterWorkerSpacesIfUsed { .. }
        | PlowFieldTrigger::BeforeUnconditionalSow
        | PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated
        | PlowFieldTrigger::AfterMajorImprovement => TriggerPhase::After,
    }
}

/// The single table: every [`CardEffect`] variant maps to its phase and tag.
pub fn meta(effect: &CardEffect) -> EffectMeta {
    match effect {
        CardEffect::AdditionalPlayCostInRounds { .. } => {
            EffectMeta::new(TriggerPhase::Before, "additional_play_cost_in_rounds")
        }
        CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_animal_acquisition_bonus_points")
        }
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_animal_market_optional_buy_same_animal",
        ),
        CardEffect::AfterAnyImprovementPlaceOnCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_improvement_place_on_card")
        }
        CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_any_player_renovation_to_house_gain_per_room",
        ),
        CardEffect::AfterAnyWoodRoomBuildGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_wood_room_build_gain")
        }
        CardEffect::AfterAnyWorkerGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_worker_gain")
        }
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_any_worker_gain_by_count_if_not_actor",
        ),
        CardEffect::AfterAnyWorkerOthersGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_worker_others_gain")
        }
        CardEffect::AfterAnyWorkerPigMarketGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_worker_pig_market_gain")
        }
        CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_any_worker_pig_market_gain_animal",
        ),
        CardEffect::AfterAnyWorkerQuarryGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_worker_quarry_gain")
        }
        CardEffect::AfterAnyWorkerPlaceOnCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_worker_place_on_card")
        }
        CardEffect::AfterAnyWorkerWoodlandPairGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_worker_woodland_pair_gain")
        }
        CardEffect::AfterBakeBreadGainIfAnimal { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_bake_bread_gain_if_animal")
        }
        CardEffect::AfterBakeBreadOptionalExchange { .. } => EffectMeta::new(
            TriggerPhase::Interrupt,
            "after_bake_bread_optional_exchange",
        ),
        CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_build_room_optional_family_growth",
        ),
        CardEffect::AfterCardPlayGainFromCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_card_play_gain_from_card")
        }
        CardEffect::AfterClayConstructionGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_clay_construction_gain")
        }
        CardEffect::AfterClaySpacePlaceClayToPlow => {
            EffectMeta::new(TriggerPhase::After, "after_clay_space_place_clay_to_plow")
        }
        CardEffect::AfterFenceBuildExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_fence_build_exchange")
        }
        CardEffect::AfterFenceBuildStable { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_fence_build_stable")
        }
        CardEffect::AfterFenceNewPastureGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_fence_new_pasture_gain")
        }
        CardEffect::AfterFencePlaceSheepOnLargePasture { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_fence_place_sheep_on_large_pasture",
        ),
        CardEffect::AfterFireplaceUpgradeGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_fireplace_upgrade_gain")
        }
        CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => EffectMeta::new(
            TriggerPhase::After,
            "after_grain_utilization_place_food_for_bonus_point",
        ),
        CardEffect::AfterHarvestBakeGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_harvest_bake_gain")
        }
        CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_harvest_choose_gain_if_at_least")
        }
        CardEffect::AfterHarvestGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_harvest_gain")
        }
        CardEffect::AfterHarvestGainIfAtLeast { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_harvest_gain_if_at_least")
        }
        CardEffect::AfterHarvestGainPointsIfHouse { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_harvest_gain_points_if_house")
        }
        CardEffect::AfterHarvestOptionalExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_harvest_optional_exchange")
        }
        CardEffect::AfterHarvestOptionalPurchase => {
            EffectMeta::new(TriggerPhase::After, "after_harvest_optional_purchase")
        }
        CardEffect::AfterHarvestPlaceOnCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_harvest_place_on_card")
        }
        CardEffect::AfterImprovementChooseGain { .. } => {
            EffectMeta::new(TriggerPhase::Interrupt, "after_improvement_choose_gain")
        }
        CardEffect::AfterImprovementGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_improvement_gain")
        }
        CardEffect::AfterImprovementGainAnimalIfMajor { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_improvement_gain_animal_if_major",
        ),
        CardEffect::AfterImprovementGainIfPrintedCost { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_improvement_gain_if_printed_cost",
        ),
        CardEffect::AfterImprovementGainPrintedCost => {
            EffectMeta::new(TriggerPhase::After, "after_improvement_gain_printed_cost")
        }
        CardEffect::AfterImprovementPlayedGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_improvement_played_gain")
        }
        CardEffect::AfterMajorImprovementPlaceOnCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_major_improvement_place_on_card")
        }
        CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_major_improvement_place_on_round_spaces",
        ),
        // A131 工芸指南: the free-play offer rides the major-improvement
        // purchase dispatch (the C115 種まき人 clay-construction family).
        CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_craft_major_improvement_play_occupations",
        ),
        CardEffect::AfterOccupationBuildStableAtCounts { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_occupation_build_stable_at_counts",
        ),
        CardEffect::AfterOccupationBakeBread => {
            EffectMeta::new(TriggerPhase::After, "after_occupation_bake_bread")
        }
        CardEffect::AfterOccupationGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_occupation_gain")
        }
        CardEffect::AfterOccupationGainPerFoodCost { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_occupation_gain_per_food_cost")
        }
        CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_occupation_play_optional_pay_for_food_per_occupation",
        ),
        CardEffect::AfterOccupationPlayOrderReward { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_occupation_play_order_reward")
        }
        CardEffect::AfterOtherPlayerFifthPersonGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_other_player_fifth_person_gain")
        }
        CardEffect::AfterOtherPlayerRenovationGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_other_player_renovation_gain")
        }
        CardEffect::AfterOtherPlayerRenovationToHouseGain { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_other_player_renovation_to_house_gain",
        ),
        CardEffect::AfterOtherPlayerRoomBuildGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_other_player_room_build_gain")
        }
        CardEffect::AfterOtherPlayerWorkerGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_other_player_worker_gain")
        }
        CardEffect::AfterOwnFamilyGrowthGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_own_family_growth_gain")
        }
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_placement_gain_if_improvements_equal_occupations",
        ),
        CardEffect::AfterReedBankExchangeReedForVegetable => EffectMeta::new(
            TriggerPhase::After,
            "after_reed_bank_exchange_reed_for_vegetable",
        ),
        CardEffect::AfterRenovationBuildStable { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_renovation_build_stable")
        }
        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => EffectMeta::new(
            TriggerPhase::After,
            "after_renovation_cancel_own_round_space_deliveries",
        ),
        CardEffect::AfterRenovationGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_renovation_gain")
        }
        CardEffect::AfterRenovationGainPerStabledPasture { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_renovation_gain_per_stabled_pasture",
        ),
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_renovation_gain_food_and_points_if_round_in_range",
        ),
        CardEffect::AfterRenovationInRounds { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_renovation_in_rounds")
        }
        CardEffect::AfterRenovationPlaceOnRoundSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_renovation_place_on_round_spaces",
        ),
        CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_renovation_place_on_round_spaces_repeating",
        ),
        CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_renovation_place_on_round_spaces_stacking",
        ),
        CardEffect::AfterRenovationRestockCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_renovation_restock_card")
        }
        CardEffect::AfterRoomBuildGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_room_build_gain")
        }
        CardEffect::AfterRoomBuildPerRoomFoodPoints { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_room_build_per_room_food_points")
        }
        CardEffect::AfterRoomBuildPlaceOnCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_room_build_place_on_card")
        }
        CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_room_build_place_on_round_spaces",
        ),
        CardEffect::AfterSowExtraCropOnPastureAdjacent { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_sow_extra_crop_on_pasture_adjacent",
        ),
        CardEffect::AfterSowGain { .. } => EffectMeta::new(TriggerPhase::Before, "before_sow_gain"),
        CardEffect::AfterSowGainIfSownAtLeast { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_sow_gain_if_sown_at_least")
        }
        CardEffect::AfterSowGainIfVegetableSown { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_sow_gain_if_vegetable_sown")
        }
        CardEffect::AfterSowGainPerDistinctCrop { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_sow_gain_per_distinct_crop")
        }
        CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_sow_gain_per_distinct_crop_including_grants",
        ),
        CardEffect::AfterSowGainPerStable { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_sow_gain_per_stable")
        }
        CardEffect::AfterSowGainWithRoundAlternative { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_sow_gain_with_round_alternative")
        }
        CardEffect::AfterStableBuiltGainFood { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_stable_built_gain_food")
        }
        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_stable_build_place_food_on_round_spaces",
        ),
        CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_stable_build_place_good_on_round_spaces",
        ),
        CardEffect::AfterStableOrdinalGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_stable_ordinal_gain")
        }
        CardEffect::AfterTurnMultipleStablesGainAnimal { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_turn_multiple_stables_gain_animal",
        ),
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_work_phase_gain_if_resource_greater_than",
        ),
        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_accumulation_at_most_grant_improvement_action",
        ),
        CardEffect::AfterWorkerAccumulationCountGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_accumulation_count_gain")
        }
        CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_animal_market_adjacent_gain",
        ),
        CardEffect::AfterWorkerBonusPoints { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_bonus_points")
        }
        CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_build_room_and_stable_gain_animal_by_house",
        ),
        CardEffect::AfterWorkerChoiceGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_choice_gain")
        }
        CardEffect::AfterWorkerSpaceAddUnderCrop => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_add_under_crop")
        }
        CardEffect::AfterWorkerGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain")
        }
        CardEffect::AfterWorkerGainAnimal { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_animal")
        }
        CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_animal_if_home_empty",
        ),
        CardEffect::AfterWorkerGainBundle { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_bundle")
        }
        CardEffect::AfterWorkerGainByOtherAccumulation { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_by_other_accumulation",
        ),
        CardEffect::AfterWorkerGainFromCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_from_card")
        }
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_if_animal_accumulation_at_least",
        ),
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_if_fences_at_least_round",
        ),
        CardEffect::AfterWorkerGainIfOwnsAnimal { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_if_owns_animal")
        }
        CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_if_pre_harvest_revealed_card",
        ),
        CardEffect::AfterWorkerGainIfRevealedInRounds { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_if_revealed_in_rounds",
        ),
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_if_same_good_accumulation_used",
        ),
        CardEffect::AfterWorkerGainIfStockAtMost { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_if_stock_at_most")
        }
        CardEffect::AfterWorkerGainIfUsed { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_if_used")
        }
        CardEffect::AfterWorkerGainInRounds { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_in_rounds")
        }
        CardEffect::AfterWorkerGainOtherAccumulationFood { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_other_accumulation_food",
        ),
        CardEffect::AfterWorkerGainPerAnimal { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_per_animal")
        }
        CardEffect::AfterWorkerGainPerBakingImprovement { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_per_baking_improvement",
        ),
        CardEffect::AfterWorkerGainPerMarketAnimal { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_per_market_animal")
        }
        CardEffect::AfterWorkerGainPerNewAnimal { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_gain_per_new_animal")
        }
        CardEffect::AfterWorkerOptionalBundleGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_optional_bundle_gain")
        }
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_buy_animal_from_table",
        ),
        CardEffect::AfterWorkerOptionalBuyBuildingResource { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_buy_building_resource",
        ),
        CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_buy_specific_animal",
        ),
        CardEffect::AfterWorkerOptionalExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_optional_exchange")
        }
        CardEffect::BeforePayOccupationCostOptionalExchange { .. } => EffectMeta::new(
            TriggerPhase::BeforeWorker,
            "before_pay_occupation_cost_optional_exchange",
        ),
        CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_family_growth_for_penalty",
        ),
        CardEffect::AfterWorkerOptionalMultiExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_optional_multi_exchange")
        }
        CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_pay_for_food_per_person_and_good",
        ),
        CardEffect::AfterWorkerOptionalPayGoodGainAnimal { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_pay_good_gain_animal",
        ),
        CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_take_other_accumulation",
        ),
        CardEffect::AfterWorkerOptionalTakeBuildingResource { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_take_building_resource",
        ),
        CardEffect::AfterWorkerOrdinalAccumulationGain { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_ordinal_accumulation_gain",
        ),
        CardEffect::AfterWorkerPayToScheduleFood { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_pay_to_schedule_food")
        }
        CardEffect::AfterWorkerPlaceOnCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_place_on_card")
        }
        CardEffect::AfterWorkerPlowExtraFromCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_plow_extra_from_card")
        }
        CardEffect::AfterWorkerRoundGatedGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_round_gated_gain")
        }
        CardEffect::AfterWorkerScheduleFood { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_schedule_food")
        }
        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_add_crop_to_single_crop_type_fields",
        ),
        CardEffect::AfterWorkerSpaceBakeBread { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_bake_bread")
        }
        // B027 工具箱: the post-turn workshop build offer rides the
        // after-worker snapshot diff.
        CardEffect::AfterTurnBuildWorkshopGrant => {
            EffectMeta::new(TriggerPhase::After, "after_turn_build_workshop_grant")
        }
        // D027 再教育: the post-renovation-turn swap offer rides the
        // after-worker snapshot diff.
        CardEffect::AfterTurnRetrainingSwapOffer => {
            EffectMeta::new(TriggerPhase::After, "after_turn_retraining_swap_offer")
        }
        CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_build_fences_replacement",
        ),
        CardEffect::AfterWorkerSpaceBuildRooms { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_build_rooms")
        }
        CardEffect::AfterWorkerSpaceBuildStable { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_build_stable")
        }
        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_build_pasture_from_gained_wood",
        ),
        CardEffect::AfterWorkerSpaceFamilyGrowth { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_family_growth")
        }
        CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_if_other_space_accumulation_gain",
        ),
        CardEffect::AfterWorkerSpaceImprovementAction { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_improvement_action")
        }
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_place_on_round_spaces",
        ),
        CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_place_stone_build_fences",
        ),
        CardEffect::AfterWorkerSpaceOptionalPlow { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_optional_plow")
        }
        CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_grant_sow_on_space")
        }
        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_place_wood_play_occupation",
        ),
        CardEffect::AfterWorkerSpacePlowFields { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_plow_fields")
        }
        CardEffect::AfterWorkerSpaceSowOneField { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_space_sow_one_field")
        }
        CardEffect::AfterWorkerSpendAnimalExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_spend_animal_exchange")
        }
        CardEffect::AfterWorkerSpendPlowField { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_spend_plow_field")
        }
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_unused_accumulation_at_least_gain",
        ),
        CardEffect::AnimalHolding { .. } => EffectMeta::new(TriggerPhase::Before, "animal_holding"),
        CardEffect::Anytime(_) => EffectMeta::new(TriggerPhase::After, "anytime"),
        CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "before_bake_bread_gain_per_accumulation_worker",
        ),
        CardEffect::BeforeBakeBreadOptionalExchange { .. } => EffectMeta::new(
            TriggerPhase::Interrupt,
            "before_bake_bread_optional_exchange",
        ),
        CardEffect::BeforeBakeGainPerAccumulationWorker { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "before_bake_gain_per_accumulation_worker",
        ),
        CardEffect::BeforeBakeOptionalExchange { .. } => {
            EffectMeta::new(TriggerPhase::Before, "before_bake_optional_exchange")
        }
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => EffectMeta::new(
            TriggerPhase::After,
            "before_cooking_improvement_move_from_card",
        ),
        CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "before_harvest_discard_field_grain_for_boars",
        ),
        CardEffect::BeforeFinalHarvestCollectAllBoardGoods => EffectMeta::new(
            TriggerPhase::After,
            "before_final_harvest_collect_all_board_goods",
        ),
        CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. } => EffectMeta::new(
            TriggerPhase::BeforeWorker,
            "before_worker_choice_and_gain_if_most_recent_round_card",
        ),
        CardEffect::BeforeWorkerGainIfAccumulatedWood { .. } => EffectMeta::new(
            TriggerPhase::BeforeWorker,
            "before_worker_gain_if_accumulated_wood",
        ),
        CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. } => EffectMeta::new(
            TriggerPhase::BeforeWorker,
            "before_worker_gain_if_most_recent_round_card",
        ),
        CardEffect::BeforeWorkerGainIfRevealedInRounds { .. } => EffectMeta::new(
            TriggerPhase::BeforeWorker,
            "before_worker_gain_if_revealed_in_rounds",
        ),
        CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. } => EffectMeta::new(
            TriggerPhase::After,
            "breeding_phase_start_gain_animal_if_unfenced_empty_stable",
        ),
        CardEffect::BuildFenceFreeFromCard { .. } => {
            EffectMeta::new(TriggerPhase::Replace, "build_fence_free_from_card")
        }
        CardEffect::CardEmptyTrigger { .. } => {
            EffectMeta::new(TriggerPhase::After, "card_empty_trigger")
        }
        CardEffect::CardThresholdTrigger { .. } => {
            EffectMeta::new(TriggerPhase::After, "card_threshold_trigger")
        }
        CardEffect::EndGameBonus { .. } => EffectMeta::new(TriggerPhase::After, "end_game_bonus"),
        CardEffect::EndGameScoreFromCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "end_game_score_from_card")
        }
        CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "end_of_work_phase_gain_if_owner_used_spaces",
        ),
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. } => EffectMeta::new(
            TriggerPhase::After,
            "end_of_work_phase_gain_if_spaces_occupied",
        ),
        CardEffect::EndScoringGainVegetablesByCardSets => EffectMeta::new(
            TriggerPhase::After,
            "end_scoring_gain_vegetables_by_card_sets",
        ),
        CardEffect::ReturningHomeGainIf { .. } => {
            EffectMeta::new(TriggerPhase::After, "returning_home_gain_if")
        }
        CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. } => EffectMeta::new(
            TriggerPhase::After,
            "returning_home_gain_points_per_newborn_from_space",
        ),
        CardEffect::ReturningHomeOptionalFamilyGrowth { .. } => {
            EffectMeta::new(TriggerPhase::After, "returning_home_optional_family_growth")
        }
        CardEffect::ReturningHomeOptionalPayment { .. } => {
            EffectMeta::new(TriggerPhase::After, "returning_home_optional_payment")
        }
        CardEffect::ReturningHomePaidFarmlandUse { .. } => {
            EffectMeta::new(TriggerPhase::After, "returning_home_paid_farmland_use")
        }
        CardEffect::ReturningHomeDiscardAllClayChoice { .. } => EffectMeta::new(
            TriggerPhase::After,
            "returning_home_discard_all_clay_choice",
        ),
        CardEffect::ReturningHomeCopyEffect { .. } => {
            EffectMeta::new(TriggerPhase::After, "returning_home_copy_effect")
        }
        CardEffect::ExchangeCardCounterForBoarOnCard { .. } => EffectMeta::new(
            TriggerPhase::After,
            "exchange_card_counter_for_boar_on_card",
        ),
        CardEffect::FeedingPhaseGainFromCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "feeding_phase_gain_from_card")
        }
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => {
            EffectMeta::new(TriggerPhase::After, "feeding_phase_gain_per_card_counter")
        }
        CardEffect::FreePlayRoundOneLaborStart => {
            EffectMeta::new(TriggerPhase::Before, "free_play_round_one_labor_start")
        }
        CardEffect::GrantActionAfterSpace { .. } => {
            EffectMeta::new(TriggerPhase::After, "grant_action_after_space")
        }
        CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_grant_sow_if_farmyard_spaces_converted",
        ),
        CardEffect::GrowFamilyNoRoom => EffectMeta::new(TriggerPhase::After, "grow_family_no_room"),
        CardEffect::HarvestBreedingOptionalBuy { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_breeding_optional_buy")
        }
        CardEffect::HarvestFeedingGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_feeding_gain")
        }
        CardEffect::HarvestFeedingOptionalExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_feeding_optional_exchange")
        }
        CardEffect::HarvestFieldBonusExchange { .. } => {
            EffectMeta::new(TriggerPhase::Interrupt, "harvest_field_bonus_exchange")
        }
        CardEffect::HarvestFieldGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_field_gain")
        }
        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => EffectMeta::new(
            TriggerPhase::After,
            "harvest_field_gain_if_grain_harvested_at_least",
        ),
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_field_gain_if_no_minor_played")
        }
        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_field_points_if_farmyard_full")
        }
        CardEffect::HarvestFieldOptionalAddCrop { .. } => {
            EffectMeta::new(TriggerPhase::Interrupt, "harvest_field_optional_add_crop")
        }
        CardEffect::HarvestFieldOptionalExchange { .. } => {
            EffectMeta::new(TriggerPhase::Interrupt, "harvest_field_optional_exchange")
        }
        CardEffect::HarvestFinalBonusExchange { .. } => {
            EffectMeta::new(TriggerPhase::Before, "harvest_final_bonus_exchange")
        }
        CardEffect::LazybonesReserveStables { .. } => {
            EffectMeta::new(TriggerPhase::After, "lazybones_reserve_stables")
        }
        CardEffect::HarvestStartBuyAnimalPerPasture { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_start_buy_animal_per_pasture")
        }
        CardEffect::HarvestStartGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_start_gain")
        }
        CardEffect::HarvestStartGainAnimalByFencedStables => EffectMeta::new(
            TriggerPhase::After,
            "harvest_start_gain_animal_by_fenced_stables",
        ),
        CardEffect::HarvestStartGainIfFields { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_start_gain_if_fields")
        }
        CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex => EffectMeta::new(
            TriggerPhase::After,
            "harvest_start_gain_bonus_point_if_grain_fields_at_least_harvest_index",
        ),
        CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. } => EffectMeta::new(
            TriggerPhase::After,
            "harvest_start_take_unbuilt_fences_and_build",
        ),
        CardEffect::MajorImprovementFreeFromCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "major_improvement_free_from_card")
        }
        CardEffect::MoveAllCardCounterToSupply { .. } => {
            EffectMeta::new(TriggerPhase::After, "move_all_card_counter_to_supply")
        }
        CardEffect::NonHarvestRoundEndBakeBread => {
            EffectMeta::new(TriggerPhase::After, "non_harvest_round_end_bake_bread")
        }
        CardEffect::NonHarvestRoundEndChooseExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "non_harvest_round_end_choose_exchange")
        }
        CardEffect::NonHarvestRoundEndFoodDebt => {
            EffectMeta::new(TriggerPhase::After, "non_harvest_round_end_food_debt")
        }
        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => EffectMeta::new(
            TriggerPhase::After,
            "non_harvest_round_end_take_vegetable_from_field_exchange",
        ),
        CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => EffectMeta::new(
            TriggerPhase::After,
            "non_harvest_round_end_move_field_vegetable_to_supply",
        ),
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => EffectMeta::new(
            TriggerPhase::After,
            "on_any_player_building_resource_converter_played",
        ),
        CardEffect::OnPlayAddGoodToSingleRemainingFields => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_add_good_to_single_remaining_fields",
        ),
        CardEffect::OnPlayAddStoneToEmptyFields { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_add_stone_to_empty_fields")
        }
        CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_barter_building_resources_for_animals",
        ),
        // E094 預言者: the granted fence action resolves inside the play's
        // Before chain, after the card's mandatory renovation half.
        CardEffect::OnPlayBuildFences => {
            EffectMeta::new(TriggerPhase::Before, "on_play_build_fences")
        }
        // C072 収穫祭計画: the immediate field phase + granted improvement
        // action resolve inside the play's Before chain (owned by
        // `dispatch_play`'s dedicated scan).
        CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_run_field_phase_then_grant_major_or_minor_improvement",
        ),
        CardEffect::OnPlayBuildFireplace => {
            EffectMeta::new(TriggerPhase::After, "on_play_build_fireplace")
        }
        // A027 窯置き場: the granted fixed-cost oven build resolves inside
        // the play's Before chain, after the card's resource gains.
        CardEffect::OnPlayBuildMajorImprovement { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_build_major_improvement")
        }
        CardEffect::OnPlayBuildPasture { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_build_pasture")
        }
        CardEffect::OnPlayBuildStable { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_build_stable")
        }
        CardEffect::OnPlayBuyAnimalWithFood { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_buy_animal_with_food")
        }
        CardEffect::OnPlayCarriageTrip => {
            EffectMeta::new(TriggerPhase::After, "on_play_carriage_trip")
        }
        CardEffect::OnPlayChoiceGain { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_choice_gain")
        }
        CardEffect::OnPlayEachPlayerChooseGain { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_each_player_choose_gain")
        }
        CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_choose_animal_double_if_round_at_most",
        ),
        CardEffect::OnPlayDiscardGrainFieldForWood { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_discard_grain_field_for_wood")
        }
        CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_double_chosen_supply_if_round_at_most",
        ),
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_draw_play_or_pass_occupation")
        }
        CardEffect::OnPlayExchange { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_exchange")
        }
        CardEffect::OnPlayExchangeAnimal { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_exchange_animal")
        }
        CardEffect::OnPlayExchangeGain { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_exchange_gain")
        }
        CardEffect::OnPlayExchangeUpTo { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_exchange_up_to")
        }
        CardEffect::OnPlayFirstOccupationImprovementBonus => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_first_occupation_improvement_bonus",
        ),
        CardEffect::OnPlayFurrows => EffectMeta::new(TriggerPhase::After, "on_play_furrows"),
        CardEffect::OnPlayGain { .. } => EffectMeta::new(TriggerPhase::Before, "on_play_gain"),
        CardEffect::OnPlayGainBegging { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_begging")
        }
        CardEffect::OnPlayGainAmountEqualRound { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_amount_equal_round")
        }
        CardEffect::OnPlayGainAnimal { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_animal")
        }
        CardEffect::OnPlayGainByAnimalTiers { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_by_animal_tiers")
        }
        CardEffect::OnPlayGainByEmptyFields { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_by_empty_fields")
        }
        CardEffect::OnPlayGainByHandOccupationCount { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_gain_by_hand_occupation_count",
        ),
        CardEffect::OnPlayGainByRemainingRounds { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_by_remaining_rounds")
        }
        CardEffect::OnPlayGainBySpace { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_by_space")
        }
        CardEffect::OnPlayGainChoice { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_choice")
        }
        CardEffect::OnPlayGainEachOtherPlayer { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_each_other_player")
        }
        CardEffect::OnPlayGainEachWithAtLeast { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_each_with_at_least")
        }
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_gain_if_harvests_equal_occupations",
        ),
        CardEffect::OnPlayGainIfHouse { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_if_house")
        }
        CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_gain_if_only_owner_with_rooms",
        ),
        CardEffect::OnPlayGainIfPlayerCount { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_if_player_count")
        }
        CardEffect::OnPlayGainIfRemainingRounds { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_if_remaining_rounds")
        }
        CardEffect::OnPlayGainIfRoomCount { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_if_room_count")
        }
        CardEffect::OnPlayGainIfRound { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_if_round")
        }
        CardEffect::OnPlayGainInRounds { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_in_rounds")
        }
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_or_exchange_animal")
        }
        CardEffect::OnPlayGainPerCompletedRoundDiv { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_per_completed_round_div")
        }
        CardEffect::OnPlayGainPerCount { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_per_count")
        }
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_per_improvement_played")
        }
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_gain_per_matching_improvement",
        ),
        CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_gain_per_other_occupation_if_first_own",
        ),
        CardEffect::OnPlayGainPerRemainingRound { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_per_remaining_round")
        }
        CardEffect::OnPlayGainPerStored { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_gain_per_stored")
        }
        CardEffect::OnPlayGainWoodPerAccumulationSpace => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_gain_wood_per_accumulation_space",
        ),
        CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_gain_wood_per_room_plus_extra_if_rooms_exceed_people",
        ),
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => EffectMeta::new(
            TriggerPhase::Replace,
            "on_play_occupation_gain_all_from_card",
        ),
        CardEffect::OnPlayPayAlternativeCost { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_pay_alternative_cost")
        }
        CardEffect::OnPlayPlaceAlternatingPayloads { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_place_alternating_payloads")
        }
        CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_place_grain_by_paid_material")
        }
        CardEffect::OnPlayPlaceFencesOnCard { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_place_fences_on_card")
        }
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_place_field_tiles_on_card")
        }
        CardEffect::OnPlayPlaceFoodOnChosenFutureRound => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_place_food_on_chosen_future_round",
        ),
        CardEffect::OnPlayPlaceOnCard { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_place_on_card")
        }
        CardEffect::OnPlayPlaceOnRoundSpaces { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_place_on_round_spaces")
        }
        CardEffect::OnPlayPlowField { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_plow_field")
        }
        CardEffect::OnPlayPlowUpTo { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_plow_up_to")
        }
        CardEffect::OnPlayImmediateAction { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_immediate_action")
        }
        CardEffect::OnPlayPlowZigzagField => {
            EffectMeta::new(TriggerPhase::Before, "on_play_plow_zigzag_field")
        }
        CardEffect::OnPlayRebuildPasturesWithFreeFences { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_rebuild_pastures_with_free_fences",
        ),
        CardEffect::OnPlayRenovate { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_renovate")
        }
        CardEffect::OnPlayReturnStablesForGood { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_return_stables_for_good")
        }
        CardEffect::OnPlayReturnWorkerFromSpace { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_return_worker_from_space")
        }
        CardEffect::OnPlayScheduleNonWoodHouse { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_schedule_non_wood_house")
        }
        CardEffect::OnPlaySiteManagerPurchase => {
            EffectMeta::new(TriggerPhase::After, "on_play_site_manager_purchase")
        }
        CardEffect::OnPlaySowCrop { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_sow_crop")
        }
        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_take_distinct_building_resources_from_accumulations",
        ),
        CardEffect::OnPlayUnstartedStageBonus => {
            EffectMeta::new(TriggerPhase::Before, "on_play_unstarted_stage_bonus")
        }
        CardEffect::OpenAirFarmer => EffectMeta::new(TriggerPhase::Before, "open_air_farmer"),
        CardEffect::OtherPlayerInterruptCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "other_player_interrupt_card")
        }
        CardEffect::OtherPlayerReactionCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "other_player_reaction_card")
        }
        CardEffect::Passive { rule } => EffectMeta::new(passive_phase(rule), "passive"),
        #[cfg(test)]
        CardEffect::PendingProbe { .. } => {
            EffectMeta::new(TriggerPhase::Interrupt, "pending_probe")
        }
        CardEffect::PlaceClayOnUnusedFarmyard => {
            EffectMeta::new(TriggerPhase::Before, "place_clay_on_unused_farmyard")
        }
        CardEffect::PlayCostPerFamilyMember { .. } => {
            EffectMeta::new(TriggerPhase::Before, "play_cost_per_family_member")
        }
        CardEffect::PlowField { trigger, .. } => EffectMeta::new(plow_phase(trigger), "plow_field"),
        CardEffect::PostPlayPassLeft => {
            EffectMeta::new(TriggerPhase::Before, "post_play_pass_left")
        }
        CardEffect::Prerequisite { .. } => EffectMeta::new(TriggerPhase::Replace, "prerequisite"),
        CardEffect::ReplantLastCropAfterHarvest => {
            EffectMeta::new(TriggerPhase::After, "replant_last_crop_after_harvest")
        }
        CardEffect::RoundEndGainFromVegetables { .. } => {
            EffectMeta::new(TriggerPhase::After, "round_end_gain_from_vegetables")
        }
        CardEffect::RoundEndGainIfBoardWoodEmpty { .. } => {
            EffectMeta::new(TriggerPhase::After, "round_end_gain_if_board_wood_empty")
        }
        CardEffect::SkipNextHarvest => EffectMeta::new(TriggerPhase::Before, "skip_next_harvest"),
        CardEffect::NextHarvestFamilyGrowthWithRoom => {
            EffectMeta::new(TriggerPhase::Before, "next_harvest_family_growth_with_room")
        }
        CardEffect::SowYieldDelta { .. } => {
            EffectMeta::new(TriggerPhase::Before, "sow_yield_delta")
        }
        CardEffect::SpecialBreed { .. } => EffectMeta::new(TriggerPhase::After, "special_breed"),
        CardEffect::StableFertilizerExtraHarvest => {
            EffectMeta::new(TriggerPhase::Interrupt, "stable_fertilizer_extra_harvest")
        }
        CardEffect::StartRoundBuildStableIfStoneHouse { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_build_stable_if_stone_house",
        ),
        CardEffect::StartRoundBuyCropsIfHarvestRound { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_buy_crops_if_harvest_round",
        ),
        CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_buy_good_for_family_food")
        }
        CardEffect::StartRoundCardChoice { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_card_choice")
        }
        CardEffect::StartRoundChooseExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_choose_exchange")
        }
        CardEffect::StartRoundCollectOwnRoundSpace => {
            EffectMeta::new(TriggerPhase::After, "start_round_collect_own_round_space")
        }
        CardEffect::StartRoundCopyUnusedRoundSpace { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_copy_unused_round_space")
        }
        CardEffect::StartRoundExchangeForFoodAndPoints { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_exchange_for_food_and_points",
        ),
        CardEffect::StartRoundGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_gain")
        }
        CardEffect::StartRoundGainFromCard { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_gain_from_card")
        }
        CardEffect::StartRoundGainIfAccumulationAtLeast { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_gain_if_accumulation_at_least",
        ),
        CardEffect::StartRoundGainIfAccumulationGrew { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_gain_if_accumulation_grew")
        }
        CardEffect::StartRoundGainIfFamilyAndRooms { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_gain_if_family_and_rooms")
        }
        CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_gain_if_food_at_least_round",
        ),
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_gain_if_goods_on_round_spaces",
        ),
        CardEffect::StartRoundGainIfLessonsOccupants { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_gain_if_lessons_occupants")
        }
        CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_gain_if_no_harvest_and_animals",
        ),
        CardEffect::StartRoundGainIfNoMinorPlayed { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_gain_if_no_minor_played")
        }
        CardEffect::StartRoundGainIfReedBedReceivedReed { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_gain_if_reed_bed_received_reed",
        ),
        CardEffect::StartRoundGainIfStoneSpaceRevealed { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_gain_if_stone_space_revealed",
        ),
        CardEffect::StartRoundGainIfStoneStock { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_gain_if_stone_stock")
        }
        CardEffect::StartRoundGainInRounds { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_gain_in_rounds")
        }
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => EffectMeta::new(
            TriggerPhase::After,
            "start_round_place_food_on_next_round_spaces",
        ),
        CardEffect::StartRoundPlayCardIfStoneHouse { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_play_card_if_stone_house")
        }
        CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. } => EffectMeta::new(
            TriggerPhase::After,
            "returning_home_play_occupation_if_lessons_empty",
        ),
        CardEffect::HarvestStartFreeOccupation => {
            EffectMeta::new(TriggerPhase::After, "harvest_start_free_occupation")
        }
        CardEffect::StartRoundPlowFieldIfHouse { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_plow_field_if_house")
        }
        CardEffect::StockProtectorFencing { .. } => {
            EffectMeta::new(TriggerPhase::After, "stock_protector_fencing")
        }
        CardEffect::WorkPhaseStartGain { .. } => {
            EffectMeta::new(TriggerPhase::After, "work_phase_start_gain")
        }
        CardEffect::WorkPhaseStartGainPointsIfResources { .. } => EffectMeta::new(
            TriggerPhase::After,
            "work_phase_start_gain_points_if_resources",
        ),
        CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_gain_per_building_resource_taken",
        ),
        CardEffect::AfterWorkerOptionalDiscardForBuildingResource { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_optional_discard_for_building_resource",
        ),
        CardEffect::CardStackLoad { .. } => {
            EffectMeta::new(TriggerPhase::Before, "card_stack_load")
        }
        CardEffect::CardStackLoadMultiset { .. } => {
            EffectMeta::new(TriggerPhase::Before, "card_stack_load_multiset")
        }
        CardEffect::AfterAnyTakeGainFromCardStack { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_any_take_gain_from_card_stack")
        }
        CardEffect::HarvestFeedingGainIfHouse { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_feeding_gain_if_house")
        }
        CardEffect::HarvestStartBasketCarrierPurchase { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_start_basket_carrier_purchase")
        }
        CardEffect::OnPlayGainByMajorImprovementsThresholds { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_gain_by_major_improvements_thresholds",
        ),
        CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_register_board_space_occ_payment",
        ),
        CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_add_animal_to_space_and_gain_per_space_animal",
        ),
        CardEffect::BeforeFinalHarvestTakeBoardBuildingResources => EffectMeta::new(
            TriggerPhase::Before,
            "before_final_harvest_take_board_building_resources",
        ),
        CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace => EffectMeta::new(
            TriggerPhase::After,
            "work_phase_start_take_building_material_from_rich_space",
        ),
        CardEffect::StartRoundPlaceFoodAndPlayMinor { .. } => {
            EffectMeta::new(TriggerPhase::After, "start_round_place_food_and_play_minor")
        }
        CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_return_or_place_exchange",
        ),
        CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_place_on_other_and_extra_worker",
        ),
        CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_space_place_and_build_fences",
        ),
        CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_forest_return_to_play_free_occ",
        ),
        CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_any_space_take_building_material",
        ),
        CardEffect::AfterWorkerPairTakeOther { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_pair_take_other")
        }
        CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_worker_animal_space_leave_one")
        }
        CardEffect::AfterWorkerPairMoveFoodGainCattle { .. } => EffectMeta::new(
            TriggerPhase::After,
            "after_worker_pair_move_food_gain_cattle",
        ),
        CardEffect::OnPlayPayAnimal { .. } => {
            EffectMeta::new(TriggerPhase::Before, "on_play_pay_animal")
        }
        CardEffect::PlayCost { .. } => EffectMeta::new(TriggerPhase::Replace, "play_cost"),
        CardEffect::AllPlayerEndGameBonus { .. } => {
            EffectMeta::new(TriggerPhase::Before, "all_player_end_game_bonus")
        }
        CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. } => EffectMeta::new(
            TriggerPhase::Before,
            "on_play_unstarted_rounds_wood_and_fence",
        ),
        CardEffect::CardActionSpace { .. } => {
            EffectMeta::new(TriggerPhase::After, "card_action_space")
        }
        CardEffect::HardCluster2Card { .. } => {
            EffectMeta::new(TriggerPhase::After, "hard_cluster2_card")
        }
        CardEffect::SpendResource { .. } => EffectMeta::new(TriggerPhase::After, "spend_resource"),
        CardEffect::WorkPhaseStartOptionalExchange { .. } => {
            EffectMeta::new(TriggerPhase::After, "work_phase_start_optional_exchange")
        }
        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => EffectMeta::new(
            TriggerPhase::After,
            "work_phase_start_take_from_accumulation_threshold",
        ),
        // E026 日時計: end-of-work-phase sow offer, After phase of
        // `EventKind::WorkPhaseEnd`. Tag kept from PR #919's
        // end-of-work-phase trigger chapter.
        CardEffect::WorkPhaseEndOfferSow { .. } => {
            EffectMeta::new(TriggerPhase::After, "work_phase_end_offer")
        }
        // E085 皮なめし職人 (Master Tanner): convert animal to food triggers
        CardEffect::ConvertAnimalToFoodBoar => {
            EffectMeta::new(TriggerPhase::After, "convert_animal_to_food_boar")
        }
        CardEffect::ConvertAnimalToFoodCattle => {
            EffectMeta::new(TriggerPhase::After, "convert_animal_to_food_cattle")
        }
        // E085 皮なめし職人: check if card becomes a room
        CardEffect::CheckCardBecomesRoom => {
            EffectMeta::new(TriggerPhase::After, "check_card_becomes_room")
        }
        // E142 密輸業者 (Smuggler): harvest feeding exchange
        CardEffect::HarvestFeedingExchange => {
            EffectMeta::new(TriggerPhase::After, "harvest_feeding_exchange")
        }
        // D076 生活保護 (Social Benefits): immediate post-feeding relief
        CardEffect::HarvestFeedingEndGainIfNoFood { .. } => {
            EffectMeta::new(TriggerPhase::After, "harvest_feeding_end_gain_if_no_food")
        }
        // D074 王家の木材 (Royal Wood): the end-of-turn wood rebate for the
        // owner's Farm Expansion / improvement-building turn, reconstructed
        // from the after-worker snapshot like D027/A048.
        CardEffect::AfterTurnWoodPaidRefund { .. } => {
            EffectMeta::new(TriggerPhase::After, "after_turn_wood_paid_refund")
        }
        // A048 削り馬 (Shaving Horse): post-deposit wood threshold exchange
        CardEffect::AfterWoodDepositThresholdExchange => {
            EffectMeta::new(TriggerPhase::After, "after_wood_deposit_threshold_exchange")
        }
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
        assert_eq!(plow_phase(&PlowFieldTrigger::OnPlay), TriggerPhase::Before);
        assert_eq!(
            plow_phase(&PlowFieldTrigger::AfterMinorFromHand),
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
