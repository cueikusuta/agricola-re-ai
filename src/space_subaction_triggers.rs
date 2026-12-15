//! Pre/post action-space sub-action and replacement-action trigger primitives (#580).
//!
//! Covers the 25-card action-space trigger family requiring:
//! - Pre-collection sub-actions (`BeforeCollect`: e.g. C015 build fences before taking boar,
//!   D016 build stable before taking sheep/cattle so incoming livestock can be housed).
//! - Post-action constrained/discounted sub-actions (`AfterAction`: A095 Fishing `<= 2` food
//!   -> Major/Minor, A115 Wood space -> sow 1 field only, A149 Traveling Players -> build room
//!   with `-1 Reed`/room, B015 Wood space -> single pasture using ONLY wood just gained + 1 free
//!   fence, B128 `-2 Clay/Stone` renovation, E130 `-1 any material` improvement).
//! - Action replacements (`ReplaceAction`: e.g. B026 Grain Utilization 2-way alternative).
//! - Last-worker-placed predicate (`C025` / `E131`).

use crate::model::{Animal, Good};
use serde::{Deserialize, Serialize};

/// Category of action space visited by a worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpaceTriggerCategory {
    WoodAccumulation,
    Fishing,
    TravelingPlayers,
    GrainUtilization,
    LivestockAccumulation(Animal),
    Other(u16),
}

/// Phase relative to the main action space resolution when a sub-action executes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubActionTiming {
    BeforeCollect,
    ReplaceAction,
    AfterAction,
}

/// Context observed when a player places a worker onto an action space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceUseTriggerContext {
    pub actor: usize,
    pub category: SpaceTriggerCategory,
    /// Accumulated good/animal count on the space at the moment of entry.
    pub accumulated_amount_at_entry: u32,
    /// True if this worker is the player's last remaining person in the current work phase.
    pub is_last_worker_of_round: bool,
}

/// Predicate gating whether an action-space sub-action trigger activates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpaceUsePredicate {
    MatchesCategory(SpaceTriggerCategory),
    AnyLivestockOf(Vec<Animal>),
    AccumulatedAtMost(u32),
    AccumulatedAtLeast(u32),
    IsLastWorkerOfRound,
    All(Vec<SpaceUsePredicate>),
}

/// Discount or constraint attached to a granted sub-action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubActionConstraint {
    Unconstrained,
    MaxFieldsToSow(u32),
    RoomBuildReedDiscountPerRoom(u32),
    SinglePastureFromGainedWoodOnly {
        gained_wood_budget: u32,
        free_fences: u32,
    },
    RenovationMaterialDiscount(u32),
    /// D016 Wooden Whey Bucket: stable built before taking Sheep/Cattle Market;
    /// wood cost differs per market (sheep 1, cattle 0) and must survive
    /// resolution so downstream execution can charge each market correctly.
    /// The exact scope is fixed for D016 (bga_checked), unlike E130's material
    /// scope which remains unresolved in its spec JSON.
    BuildStableWoodCost(u32),
    ImprovementSingleMaterialDiscount(u32),
    ChoiceOfTwoAlternatives {
        option_a: String,
        option_b: String,
    },
}

/// Concrete sub-action kind granted by a trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GrantedSubActionKind {
    BuildFences,
    BuildStable,
    BuildRooms,
    Renovate,
    Sow,
    Plow,
    BakeBread,
    MajorOrMinorImprovement,
    PlayOccupation,
    CustomReplacement,
}

/// Registered action-space sub-action trigger owned by a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceSubActionTriggerSpec {
    pub card_id: String,
    pub owner: usize,
    pub timing: SubActionTiming,
    pub predicate: SpaceUsePredicate,
    pub sub_action: GrantedSubActionKind,
    pub constraint: SubActionConstraint,
}

/// Resolved sub-action offer ready to enqueue in the work-phase flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedSpaceSubAction {
    pub card_id: String,
    pub timing: SubActionTiming,
    pub sub_action: GrantedSubActionKind,
    pub constraint: SubActionConstraint,
}

fn eval_predicate(ctx: &SpaceUseTriggerContext, pred: &SpaceUsePredicate) -> bool {
    match pred {
        SpaceUsePredicate::MatchesCategory(cat) => ctx.category == *cat,
        SpaceUsePredicate::AnyLivestockOf(species_list) => match ctx.category {
            SpaceTriggerCategory::LivestockAccumulation(a) => species_list.contains(&a),
            _ => false,
        },
        SpaceUsePredicate::AccumulatedAtMost(max) => ctx.accumulated_amount_at_entry <= *max,
        SpaceUsePredicate::AccumulatedAtLeast(min) => ctx.accumulated_amount_at_entry >= *min,
        SpaceUsePredicate::IsLastWorkerOfRound => ctx.is_last_worker_of_round,
        SpaceUsePredicate::All(parts) => parts.iter().all(|p| eval_predicate(ctx, p)),
    }
}

/// Dispatches matching triggers for a specific `timing` (`BeforeCollect`, `ReplaceAction`,
/// or `AfterAction`), dynamically binding B015's `gained_wood_budget` from the entry count.
pub fn dispatch_space_subaction_triggers(
    ctx: &SpaceUseTriggerContext,
    timing: SubActionTiming,
    specs: &[SpaceSubActionTriggerSpec],
) -> Vec<ResolvedSpaceSubAction> {
    let mut out = Vec::new();
    for spec in specs {
        if spec.owner != ctx.actor || spec.timing != timing {
            continue;
        }
        if !eval_predicate(ctx, &spec.predicate) {
            continue;
        }
        let constraint = match &spec.constraint {
            SubActionConstraint::SinglePastureFromGainedWoodOnly { free_fences, .. } => {
                SubActionConstraint::SinglePastureFromGainedWoodOnly {
                    gained_wood_budget: ctx.accumulated_amount_at_entry,
                    free_fences: *free_fences,
                }
            }
            other => other.clone(),
        };
        out.push(ResolvedSpaceSubAction {
            card_id: spec.card_id.clone(),
            timing: spec.timing,
            sub_action: spec.sub_action,
            constraint,
        });
    }
    out
}

/// Validates B015 Carpenter's Bench single-pasture fence cost:
/// player may build at most 1 pasture using ONLY `gained_wood_budget` plus `free_fences`.
pub fn validate_b015_gained_wood_pasture(
    pastures_built: u32,
    fences_needed: u32,
    gained_wood_budget: u32,
    free_fences: u32,
) -> Result<u32, String> {
    if pastures_built != 1 {
        return Err(format!(
            "B015 allows exactly 1 pasture, attempted {}",
            pastures_built
        ));
    }
    if fences_needed == 0 {
        return Err("pasture requires at least 1 fence".to_string());
    }
    let wood_to_pay = fences_needed.saturating_sub(free_fences);
    if wood_to_pay > gained_wood_budget {
        return Err(format!(
            "fences need {} wood after {} free fence(s), exceeding gained wood budget {}",
            wood_to_pay, free_fences, gained_wood_budget
        ));
    }
    Ok(wood_to_pay)
}

/// Computes A149 discounted room-build reed cost (`rooms * (2 - discount_per_room)`).
pub fn discounted_room_reed_cost(rooms_built: u32, reed_discount_per_room: u32) -> u32 {
    let per_room = 2u32.saturating_sub(reed_discount_per_room);
    rooms_built.saturating_mul(per_room)
}

/// Applies E130 `-1 any single material` discount to an improvement cost bundle.
///
/// The exact resource scope of E130's discount (building materials only, or any
/// resource including crops/food) is unresolved in
/// `data/bga-card-specs/E130.json` (`review.unresolved_fields`), so this helper
/// deliberately accepts whichever `Good` is chosen instead of hard-coding
/// building materials as the confirmed scope. The chosen material must be
/// present in the base cost bundle.
pub fn apply_single_material_discount(
    base_costs: &[(Good, u32)],
    chosen_material: Good,
    discount: u32,
) -> Result<Vec<(Good, u32)>, String> {
    let mut applied = false;
    let mut result = Vec::with_capacity(base_costs.len());
    for &(good, amt) in base_costs {
        if good == chosen_material && !applied {
            applied = true;
            let left = amt.saturating_sub(discount);
            if left > 0 {
                result.push((good, left));
            }
        } else {
            result.push((good, amt));
        }
    }
    if !applied {
        return Err(format!(
            "chosen discount material {:?} is not in base costs",
            chosen_material
        ));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_collect_c015_and_d016_fire_before_livestock_collection() {
        let specs = vec![
            SpaceSubActionTriggerSpec {
                card_id: "C015".to_string(),
                owner: 0,
                timing: SubActionTiming::BeforeCollect,
                predicate: SpaceUsePredicate::MatchesCategory(
                    SpaceTriggerCategory::LivestockAccumulation(Animal::Boar),
                ),
                sub_action: GrantedSubActionKind::BuildFences,
                constraint: SubActionConstraint::Unconstrained,
            },
            SpaceSubActionTriggerSpec {
                card_id: "D016".to_string(),
                owner: 0,
                timing: SubActionTiming::BeforeCollect,
                predicate: SpaceUsePredicate::MatchesCategory(
                    SpaceTriggerCategory::LivestockAccumulation(Animal::Sheep),
                ),
                sub_action: GrantedSubActionKind::BuildStable,
                constraint: SubActionConstraint::BuildStableWoodCost(1),
            },
            SpaceSubActionTriggerSpec {
                card_id: "D016".to_string(),
                owner: 0,
                timing: SubActionTiming::BeforeCollect,
                predicate: SpaceUsePredicate::MatchesCategory(
                    SpaceTriggerCategory::LivestockAccumulation(Animal::Cattle),
                ),
                sub_action: GrantedSubActionKind::BuildStable,
                constraint: SubActionConstraint::BuildStableWoodCost(0),
            },
        ];

        let boar_ctx = SpaceUseTriggerContext {
            actor: 0,
            category: SpaceTriggerCategory::LivestockAccumulation(Animal::Boar),
            accumulated_amount_at_entry: 2,
            is_last_worker_of_round: false,
        };
        let before =
            dispatch_space_subaction_triggers(&boar_ctx, SubActionTiming::BeforeCollect, &specs);
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].card_id, "C015");
        assert!(
            dispatch_space_subaction_triggers(&boar_ctx, SubActionTiming::AfterAction, &specs)
                .is_empty()
        );

        let sheep_ctx = SpaceUseTriggerContext {
            category: SpaceTriggerCategory::LivestockAccumulation(Animal::Sheep),
            ..boar_ctx
        };
        let before_sheep =
            dispatch_space_subaction_triggers(&sheep_ctx, SubActionTiming::BeforeCollect, &specs);
        assert_eq!(before_sheep.len(), 1);
        assert_eq!(before_sheep[0].card_id, "D016");
        assert_eq!(
            before_sheep[0].constraint,
            SubActionConstraint::BuildStableWoodCost(1)
        );

        let cattle_ctx = SpaceUseTriggerContext {
            category: SpaceTriggerCategory::LivestockAccumulation(Animal::Cattle),
            ..boar_ctx
        };
        let before_cattle =
            dispatch_space_subaction_triggers(&cattle_ctx, SubActionTiming::BeforeCollect, &specs);
        assert_eq!(before_cattle.len(), 1);
        assert_eq!(before_cattle[0].card_id, "D016");
        assert_eq!(
            before_cattle[0].constraint,
            SubActionConstraint::BuildStableWoodCost(0)
        );
    }

    #[test]
    fn a095_a115_a149_b015_e130_and_last_worker_predicates() {
        let specs = vec![
            SpaceSubActionTriggerSpec {
                card_id: "A095".to_string(),
                owner: 0,
                timing: SubActionTiming::AfterAction,
                predicate: SpaceUsePredicate::All(vec![
                    SpaceUsePredicate::MatchesCategory(SpaceTriggerCategory::Fishing),
                    SpaceUsePredicate::AccumulatedAtMost(2),
                ]),
                sub_action: GrantedSubActionKind::MajorOrMinorImprovement,
                constraint: SubActionConstraint::Unconstrained,
            },
            SpaceSubActionTriggerSpec {
                card_id: "B015".to_string(),
                owner: 0,
                timing: SubActionTiming::AfterAction,
                predicate: SpaceUsePredicate::MatchesCategory(
                    SpaceTriggerCategory::WoodAccumulation,
                ),
                sub_action: GrantedSubActionKind::BuildFences,
                constraint: SubActionConstraint::SinglePastureFromGainedWoodOnly {
                    gained_wood_budget: 0,
                    free_fences: 1,
                },
            },
            SpaceSubActionTriggerSpec {
                card_id: "C025".to_string(),
                owner: 0,
                timing: SubActionTiming::AfterAction,
                predicate: SpaceUsePredicate::IsLastWorkerOfRound,
                sub_action: GrantedSubActionKind::BakeBread,
                constraint: SubActionConstraint::Unconstrained,
            },
        ];

        // A095 fires on Fishing with 2 food, not 3 food
        let fish_ok = SpaceUseTriggerContext {
            actor: 0,
            category: SpaceTriggerCategory::Fishing,
            accumulated_amount_at_entry: 2,
            is_last_worker_of_round: true,
        };
        let fish_res =
            dispatch_space_subaction_triggers(&fish_ok, SubActionTiming::AfterAction, &specs);
        assert_eq!(fish_res.len(), 2); // A095 + C025 (last worker)

        let fish_too_much = SpaceUseTriggerContext {
            accumulated_amount_at_entry: 3,
            is_last_worker_of_round: false,
            ..fish_ok
        };
        assert!(dispatch_space_subaction_triggers(
            &fish_too_much,
            SubActionTiming::AfterAction,
            &specs
        )
        .is_empty());

        // B015 binds gained wood = 3 + 1 free fence -> 4-fence pasture costs 3 wood
        let wood_ctx = SpaceUseTriggerContext {
            actor: 0,
            category: SpaceTriggerCategory::WoodAccumulation,
            accumulated_amount_at_entry: 3,
            is_last_worker_of_round: false,
        };
        let wood_res =
            dispatch_space_subaction_triggers(&wood_ctx, SubActionTiming::AfterAction, &specs);
        assert_eq!(
            wood_res[0].constraint,
            SubActionConstraint::SinglePastureFromGainedWoodOnly {
                gained_wood_budget: 3,
                free_fences: 1,
            }
        );
        assert_eq!(validate_b015_gained_wood_pasture(1, 4, 3, 1), Ok(3));
        assert!(validate_b015_gained_wood_pasture(2, 4, 3, 1).is_err());
        assert!(validate_b015_gained_wood_pasture(1, 6, 3, 1).is_err());

        // A149 reed discount & E130 any-material discount
        assert_eq!(discounted_room_reed_cost(2, 1), 2);
        assert_eq!(
            apply_single_material_discount(&[(Good::Clay, 2), (Good::Stone, 1)], Good::Stone, 1),
            Ok(vec![(Good::Clay, 2)])
        );
        assert_eq!(
            apply_single_material_discount(&[(Good::Wood, 3)], Good::Wood, 1),
            Ok(vec![(Good::Wood, 2)])
        );
        assert_eq!(
            apply_single_material_discount(&[(Good::Reed, 1)], Good::Reed, 1),
            Ok(vec![])
        );
        // E130's exact resource scope is unresolved
        // (data/bga-card-specs/E130.json review.unresolved_fields), so crops/food
        // must be accepted as discount targets just like building materials.
        assert_eq!(
            apply_single_material_discount(&[(Good::Grain, 1), (Good::Food, 2)], Good::Grain, 1),
            Ok(vec![(Good::Food, 2)])
        );
        assert_eq!(
            apply_single_material_discount(&[(Good::Vegetable, 2)], Good::Vegetable, 1),
            Ok(vec![(Good::Vegetable, 1)])
        );
        // A material absent from the cost bundle cannot be discounted.
        assert!(apply_single_material_discount(&[(Good::Wood, 2)], Good::Food, 1).is_err());
    }
}
