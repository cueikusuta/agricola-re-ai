//! M8-2 (#109): Unified legal detail action API decoupled from AI candidate generation.
//!
//! Provides a shared engine-level contract for:
//! - Staged detail parameter inquiry, legality validation, and execution gating across
//!   both human UI and CPU search (`DetailActorSource::HumanUi` / `DetailActorSource::CpuSearch`).
//! - Full 7-category legality validation (fences, fields, sow, animal placement,
//!   rooms/renovation, feeding, and free actions), including legal detail moves that
//!   `SimpleDetails` heuristics do not generate.
//! - Strictly read-only free-action dry-run evaluation (`dry_run_free_action`).
//! - AI observation boundary verification ensuring hidden hands, internal RNG seeds,
//!   and unrevealed future round order are never leaked.
//!
//! Issue #2651 clarification: `validate_detail_submission` below is a pure
//! payload-shape check over caller-supplied fields (for example the
//! `adjacency_satisfied` / `contiguous_and_unobstructed` booleans). It is
//! **not** the engine legality authority and its `Ok` never authorizes a
//! commit. Legality against a real `Game` goes through
//! `crate::legal_action_api` dry-runs (`Game::apply` / `apply_free` on a
//! clone), `Game::validate_action` / `Game::validate_free`, and the
//! `Episode` describe/preview/commit API in `crate::api`.

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The 7 detail-action categories audited by M8-2 (#109).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DetailCategory {
    Fences,
    Fields,
    Sow,
    AnimalPlacement,
    RoomsAndRenovation,
    Feeding,
    FreeAction,
}

/// Origin of a detail submission. Both paths MUST pass the identical validator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetailActorSource {
    HumanUi,
    CpuSearch,
}

/// Lifecycle stage of the staged detail parameter API contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetailStage {
    SelectCategory,
    QueryParameters,
    ValidateLegality,
    ReadyToExecute,
}

/// Interactive hint returned while querying staged detail parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedDetailPrompt {
    pub category: DetailCategory,
    pub stage: DetailStage,
    pub required_fields: Vec<String>,
    pub allow_non_simple_details: bool,
}

/// Timing window in which a free action is being attempted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreeActionTiming {
    WorkPhase,
    HarvestFeeding,
    AnytimeDuringTurn,
    OpponentTurn,
}

/// Specification of a free-action conversion for read-only dry-run evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeActionSpec {
    pub card_id: String,
    pub input_good: Good,
    pub input_amount: u32,
    pub output_good: Good,
    pub output_amount: u32,
    pub allowed_timing: FreeActionTiming,
    pub current_timing: FreeActionTiming,
    pub reversible_after_reveal: bool,
}

/// Result of a strictly read-only free-action dry-run (original `Supply` is never mutated).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeActionDryRunOutcome {
    pub card_id: String,
    pub spent: (Good, u32),
    pub gained: (Good, u32),
    pub resulting_supply: Supply,
}

/// Concrete detail payload submitted for unified legality validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetailPayload {
    Fences {
        /// Enclosed pasture tile indices (0..15).
        enclosed_tiles: Vec<u8>,
        /// Required fence count for the proposed enclosure.
        fences_needed: u32,
        /// Available wood in player supply.
        available_wood: u32,
        /// Remaining fence pieces in personal reserve (max 15).
        fences_remaining: u32,
        /// Whether all enclosed tiles are orthogonally connected & unobstructed.
        contiguous_and_unobstructed: bool,
    },
    Fields {
        /// Target tile indices to plow (0..15).
        target_tiles: Vec<u8>,
        /// Already occupied tile indices (rooms/stables/pastures/fields).
        occupied_tiles: BTreeSet<u8>,
        /// Whether orthogonal adjacency to existing fields is satisfied.
        adjacency_satisfied: bool,
    },
    Sow {
        /// Empty field indices chosen for sowing.
        field_tiles: Vec<u8>,
        /// Crop chosen per field (`Good::Grain` or `Good::Vegetable`).
        crops: Vec<Good>,
        /// Available grain in supply.
        available_grain: u32,
        /// Available vegetable in supply.
        available_vegetable: u32,
    },
    AnimalPlacement {
        /// `(slot_id, animal, count)` allocations across pastures/house/cards.
        allocations: Vec<(u8, Animal, u32)>,
        /// Total capacity per slot `(slot_id, capacity, existing_animal)`.
        slot_capacities: Vec<(u8, u32, Option<Animal>)>,
        /// Total incoming animals to place or explicitly release.
        expected_total: u32,
    },
    RoomsAndRenovation {
        is_renovation: bool,
        target_tiles: Vec<u8>,
        adjacency_satisfied: bool,
        required_costs: Vec<(Good, u32)>,
        supply: Supply,
        already_max_house_tier: bool,
    },
    Feeding {
        food_needed: u32,
        food_paid: u32,
        begging_cards_taken: u32,
        available_food: u32,
    },
    FreeAction {
        spec: FreeActionSpec,
        supply: Supply,
        undo_requested_after_hidden_reveal: bool,
    },
}

/// Unified detail action submission from either Human UI or CPU search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailSubmission {
    pub actor: DetailActorSource,
    pub generated_by_simple_details: bool,
    pub payload: DetailPayload,
}

/// Structured rejection reason returned when a detail submission violates rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetailRejectionReason {
    EmptySelection,
    OutOfBoundsTile(u8),
    DuplicateTile(u8),
    TileAlreadyOccupied(u8),
    DiscontiguousOrObstructedPlacement,
    AdjacencyViolation,
    InsufficientResource {
        good: Good,
        required: u32,
        available: u32,
    },
    InsufficientFenceReserve {
        required: u32,
        remaining: u32,
    },
    InvalidCropKind(Good),
    MismatchedFieldAndCropCount {
        fields: usize,
        crops: usize,
    },
    InvalidAnimalSlot(u8),
    MixedAnimalSpeciesInSlot {
        slot_id: u8,
        existing: Animal,
        attempted: Animal,
    },
    SlotCapacityExceeded {
        slot_id: u8,
        capacity: u32,
        attempted: u32,
    },
    AnimalCountMismatch {
        expected: u32,
        allocated: u32,
    },
    AlreadyMaxHouseTier,
    InvalidFeedingBalance {
        needed: u32,
        covered: u32,
    },
    InvalidActivationTiming {
        allowed: FreeActionTiming,
        actual: FreeActionTiming,
    },
    ZeroConversionAmount,
    IllegalUndoAfterReveal,
}

/// Outcome of unified legality validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailValidationResult {
    pub category: DetailCategory,
    pub actor: DetailActorSource,
    pub accepted_outside_simple_details: bool,
    pub stage_after_validation: DetailStage,
}

/// Audit summary verifying that an AI observation does not leak hidden game state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationVisibilityAudit {
    pub hidden_opponent_hand_cards: usize,
    pub internal_seed_exposed: bool,
    pub future_round_order_exposed: bool,
}

/// Returns the staged detail parameter prompt for a given category.
pub fn query_staged_prompt(category: DetailCategory) -> StagedDetailPrompt {
    let required_fields = match category {
        DetailCategory::Fences => vec!["enclosed_tiles", "fences_needed"],
        DetailCategory::Fields => vec!["target_tiles"],
        DetailCategory::Sow => vec!["field_tiles", "crops"],
        DetailCategory::AnimalPlacement => vec!["allocations"],
        DetailCategory::RoomsAndRenovation => vec!["is_renovation", "target_tiles", "costs"],
        DetailCategory::Feeding => vec!["food_paid", "begging_cards_taken"],
        DetailCategory::FreeAction => vec!["card_id", "input_amount", "timing"],
    };
    StagedDetailPrompt {
        category,
        stage: DetailStage::QueryParameters,
        required_fields: required_fields.into_iter().map(str::to_string).collect(),
        allow_non_simple_details: true,
    }
}

/// Strictly read-only dry-run for a free action. Never mutates `supply`.
pub fn dry_run_free_action(
    spec: &FreeActionSpec,
    supply: &Supply,
    undo_requested_after_hidden_reveal: bool,
) -> Result<FreeActionDryRunOutcome, DetailRejectionReason> {
    if undo_requested_after_hidden_reveal && !spec.reversible_after_reveal {
        return Err(DetailRejectionReason::IllegalUndoAfterReveal);
    }
    if spec.input_amount == 0 || spec.output_amount == 0 {
        return Err(DetailRejectionReason::ZeroConversionAmount);
    }
    let timing_ok = match (spec.allowed_timing, spec.current_timing) {
        (_, FreeActionTiming::OpponentTurn) => false,
        (FreeActionTiming::AnytimeDuringTurn, _) => true,
        (allowed, actual) => allowed == actual,
    };
    if !timing_ok {
        return Err(DetailRejectionReason::InvalidActivationTiming {
            allowed: spec.allowed_timing,
            actual: spec.current_timing,
        });
    }

    let available = supply.get(spec.input_good);
    if available < spec.input_amount {
        return Err(DetailRejectionReason::InsufficientResource {
            good: spec.input_good,
            required: spec.input_amount,
            available,
        });
    }

    let mut simulated = supply.clone();
    if simulated.pay(spec.input_good, spec.input_amount).is_err() {
        return Err(DetailRejectionReason::InsufficientResource {
            good: spec.input_good,
            required: spec.input_amount,
            available,
        });
    }
    simulated.gain(spec.output_good, spec.output_amount);

    Ok(FreeActionDryRunOutcome {
        card_id: spec.card_id.clone(),
        spent: (spec.input_good, spec.input_amount),
        gained: (spec.output_good, spec.output_amount),
        resulting_supply: simulated,
    })
}

/// Pure payload-shape validator over caller-supplied fields, shared by the
/// human-UI and CPU-search *submission shapes* in this module.
///
/// This does not consult a `Game`: facts such as adjacency or occupancy are
/// inputs, not engine-derived results. Engine legality for a concrete
/// `Action` / `FreeAction` is decided by `Game::validate_action`,
/// `Game::validate_free`, and the dry-run/commit paths in
/// `crate::legal_action_api` and `crate::api` (Issue #2651).
pub fn validate_detail_submission(
    submission: &DetailSubmission,
) -> Result<DetailValidationResult, DetailRejectionReason> {
    let category = match &submission.payload {
        DetailPayload::Fences {
            enclosed_tiles,
            fences_needed,
            available_wood,
            fences_remaining,
            contiguous_and_unobstructed,
        } => {
            if enclosed_tiles.is_empty() || *fences_needed == 0 {
                return Err(DetailRejectionReason::EmptySelection);
            }
            validate_unique_board_tiles(enclosed_tiles)?;
            if !*contiguous_and_unobstructed {
                return Err(DetailRejectionReason::DiscontiguousOrObstructedPlacement);
            }
            if *fences_needed > *fences_remaining {
                return Err(DetailRejectionReason::InsufficientFenceReserve {
                    required: *fences_needed,
                    remaining: *fences_remaining,
                });
            }
            if *fences_needed > *available_wood {
                return Err(DetailRejectionReason::InsufficientResource {
                    good: Good::Wood,
                    required: *fences_needed,
                    available: *available_wood,
                });
            }
            DetailCategory::Fences
        }
        DetailPayload::Fields {
            target_tiles,
            occupied_tiles,
            adjacency_satisfied,
        } => {
            if target_tiles.is_empty() {
                return Err(DetailRejectionReason::EmptySelection);
            }
            validate_unique_board_tiles(target_tiles)?;
            for &tile in target_tiles {
                if occupied_tiles.contains(&tile) {
                    return Err(DetailRejectionReason::TileAlreadyOccupied(tile));
                }
            }
            if !*adjacency_satisfied {
                return Err(DetailRejectionReason::AdjacencyViolation);
            }
            DetailCategory::Fields
        }
        DetailPayload::Sow {
            field_tiles,
            crops,
            available_grain,
            available_vegetable,
        } => {
            if field_tiles.is_empty() {
                return Err(DetailRejectionReason::EmptySelection);
            }
            if field_tiles.len() != crops.len() {
                return Err(DetailRejectionReason::MismatchedFieldAndCropCount {
                    fields: field_tiles.len(),
                    crops: crops.len(),
                });
            }
            validate_unique_board_tiles(field_tiles)?;
            let mut grain_needed = 0u32;
            let mut veg_needed = 0u32;
            for &crop in crops {
                match crop {
                    Good::Grain => grain_needed += 1,
                    Good::Vegetable => veg_needed += 1,
                    other => return Err(DetailRejectionReason::InvalidCropKind(other)),
                }
            }
            if grain_needed > *available_grain {
                return Err(DetailRejectionReason::InsufficientResource {
                    good: Good::Grain,
                    required: grain_needed,
                    available: *available_grain,
                });
            }
            if veg_needed > *available_vegetable {
                return Err(DetailRejectionReason::InsufficientResource {
                    good: Good::Vegetable,
                    required: veg_needed,
                    available: *available_vegetable,
                });
            }
            DetailCategory::Sow
        }
        DetailPayload::AnimalPlacement {
            allocations,
            slot_capacities,
            expected_total,
        } => {
            let mut allocated_total = 0u32;
            let mut per_slot_counts: Vec<(u8, Animal, u32)> = Vec::new();
            for &(slot_id, animal, count) in allocations {
                let Some(&(_, capacity, existing_species)) =
                    slot_capacities.iter().find(|&&(id, _, _)| id == slot_id)
                else {
                    return Err(DetailRejectionReason::InvalidAnimalSlot(slot_id));
                };
                if let Some(existing) = existing_species {
                    if existing != animal {
                        return Err(DetailRejectionReason::MixedAnimalSpeciesInSlot {
                            slot_id,
                            existing,
                            attempted: animal,
                        });
                    }
                }
                if let Some(entry) = per_slot_counts.iter_mut().find(|(id, _, _)| *id == slot_id) {
                    if entry.1 != animal {
                        return Err(DetailRejectionReason::MixedAnimalSpeciesInSlot {
                            slot_id,
                            existing: entry.1,
                            attempted: animal,
                        });
                    }
                    entry.2 += count;
                    if entry.2 > capacity {
                        return Err(DetailRejectionReason::SlotCapacityExceeded {
                            slot_id,
                            capacity,
                            attempted: entry.2,
                        });
                    }
                } else {
                    if count > capacity {
                        return Err(DetailRejectionReason::SlotCapacityExceeded {
                            slot_id,
                            capacity,
                            attempted: count,
                        });
                    }
                    per_slot_counts.push((slot_id, animal, count));
                }
                allocated_total += count;
            }
            if allocated_total != *expected_total {
                return Err(DetailRejectionReason::AnimalCountMismatch {
                    expected: *expected_total,
                    allocated: allocated_total,
                });
            }
            DetailCategory::AnimalPlacement
        }
        DetailPayload::RoomsAndRenovation {
            is_renovation,
            target_tiles,
            adjacency_satisfied,
            required_costs,
            supply,
            already_max_house_tier,
        } => {
            if *is_renovation {
                if *already_max_house_tier {
                    return Err(DetailRejectionReason::AlreadyMaxHouseTier);
                }
            } else {
                if target_tiles.is_empty() {
                    return Err(DetailRejectionReason::EmptySelection);
                }
                validate_unique_board_tiles(target_tiles)?;
                if !*adjacency_satisfied {
                    return Err(DetailRejectionReason::AdjacencyViolation);
                }
            }
            let mut simulated = supply.clone();
            for &(good, amount) in required_costs {
                let available = simulated.get(good);
                if simulated.pay(good, amount).is_err() {
                    return Err(DetailRejectionReason::InsufficientResource {
                        good,
                        required: amount,
                        available,
                    });
                }
            }
            DetailCategory::RoomsAndRenovation
        }
        DetailPayload::Feeding {
            food_needed,
            food_paid,
            begging_cards_taken,
            available_food,
        } => {
            if *food_paid > *available_food {
                return Err(DetailRejectionReason::InsufficientResource {
                    good: Good::Food,
                    required: *food_paid,
                    available: *available_food,
                });
            }
            let covered = food_paid.saturating_add(*begging_cards_taken);
            if covered != *food_needed {
                return Err(DetailRejectionReason::InvalidFeedingBalance {
                    needed: *food_needed,
                    covered,
                });
            }
            DetailCategory::Feeding
        }
        DetailPayload::FreeAction {
            spec,
            supply,
            undo_requested_after_hidden_reveal,
        } => {
            let _ = dry_run_free_action(spec, supply, *undo_requested_after_hidden_reveal)?;
            DetailCategory::FreeAction
        }
    };

    Ok(DetailValidationResult {
        category,
        actor: submission.actor,
        accepted_outside_simple_details: !submission.generated_by_simple_details,
        stage_after_validation: DetailStage::ReadyToExecute,
    })
}

/// Filters candidate detail submissions for CPU search using the shared validator first,
/// then applying an optional heuristic cap without ever altering human legality.
pub fn filter_cpu_candidates(
    candidates: &[DetailSubmission],
    max_branching: usize,
) -> Vec<DetailSubmission> {
    candidates
        .iter()
        .filter(|sub| validate_detail_submission(sub).is_ok())
        .take(max_branching)
        .cloned()
        .collect()
}

/// Verifies that an AI observation exposes no hidden hands, internal seed, or future round order.
pub fn audit_ai_observation_boundary(
    audit: &ObservationVisibilityAudit,
) -> Result<(), &'static str> {
    if audit.hidden_opponent_hand_cards > 0 {
        return Err("AI observation leaked hidden opponent hand cards");
    }
    if audit.internal_seed_exposed {
        return Err("AI observation leaked internal RNG seed");
    }
    if audit.future_round_order_exposed {
        return Err("AI observation leaked unrevealed future round order");
    }
    Ok(())
}

fn validate_unique_board_tiles(tiles: &[u8]) -> Result<(), DetailRejectionReason> {
    let mut seen = BTreeSet::new();
    for &tile in tiles {
        if tile >= 15 {
            return Err(DetailRejectionReason::OutOfBoundsTile(tile));
        }
        if !seen.insert(tile) {
            return Err(DetailRejectionReason::DuplicateTile(tile));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_supply() -> Supply {
        let mut s = Supply::default();
        s.gain(Good::Wood, 6);
        s.gain(Good::Clay, 4);
        s.gain(Good::Reed, 2);
        s.gain(Good::Grain, 2);
        s.gain(Good::Vegetable, 1);
        s.gain(Good::Food, 3);
        s
    }

    #[test]
    fn staged_prompt_allows_non_simple_details_for_all_categories() {
        let categories = [
            DetailCategory::Fences,
            DetailCategory::Fields,
            DetailCategory::Sow,
            DetailCategory::AnimalPlacement,
            DetailCategory::RoomsAndRenovation,
            DetailCategory::Feeding,
            DetailCategory::FreeAction,
        ];
        for cat in categories {
            let prompt = query_staged_prompt(cat);
            assert_eq!(prompt.category, cat);
            assert_eq!(prompt.stage, DetailStage::QueryParameters);
            assert!(prompt.allow_non_simple_details);
            assert!(!prompt.required_fields.is_empty());
        }
    }

    #[test]
    fn human_and_cpu_share_identical_validator_and_accept_non_simple_details() {
        let payload = DetailPayload::Fences {
            enclosed_tiles: vec![2, 3, 7],
            fences_needed: 8,
            available_wood: 8,
            fences_remaining: 15,
            contiguous_and_unobstructed: true,
        };
        let human = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: payload.clone(),
        };
        let cpu = DetailSubmission {
            actor: DetailActorSource::CpuSearch,
            generated_by_simple_details: false,
            payload,
        };
        let res_h = validate_detail_submission(&human).expect("non-simple fence shape is legal");
        let res_c = validate_detail_submission(&cpu).expect("cpu shares validator");
        assert!(res_h.accepted_outside_simple_details);
        assert_eq!(res_h.stage_after_validation, DetailStage::ReadyToExecute);
        assert_eq!(res_h.category, res_c.category);
    }

    #[test]
    fn full_seven_category_legal_and_illegal_matrix() {
        // 1. Fences illegal: insufficient fence reserve
        let bad_fence = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::Fences {
                enclosed_tiles: vec![0, 1],
                fences_needed: 6,
                available_wood: 10,
                fences_remaining: 4,
                contiguous_and_unobstructed: true,
            },
        };
        assert_eq!(
            validate_detail_submission(&bad_fence),
            Err(DetailRejectionReason::InsufficientFenceReserve {
                required: 6,
                remaining: 4
            })
        );

        // 2. Fields legal & illegal (occupied / adjacency)
        let mut occupied = BTreeSet::new();
        occupied.insert(0);
        let ok_field = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::Fields {
                target_tiles: vec![4],
                occupied_tiles: occupied.clone(),
                adjacency_satisfied: true,
            },
        };
        assert!(validate_detail_submission(&ok_field).is_ok());

        let bad_field = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::Fields {
                target_tiles: vec![0],
                occupied_tiles: occupied,
                adjacency_satisfied: true,
            },
        };
        assert_eq!(
            validate_detail_submission(&bad_field),
            Err(DetailRejectionReason::TileAlreadyOccupied(0))
        );

        // 3. Sow legal & illegal crop
        let ok_sow = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::Sow {
                field_tiles: vec![1, 2],
                crops: vec![Good::Grain, Good::Vegetable],
                available_grain: 1,
                available_vegetable: 1,
            },
        };
        assert!(validate_detail_submission(&ok_sow).is_ok());

        let bad_sow = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::Sow {
                field_tiles: vec![1],
                crops: vec![Good::Wood],
                available_grain: 2,
                available_vegetable: 2,
            },
        };
        assert_eq!(
            validate_detail_submission(&bad_sow),
            Err(DetailRejectionReason::InvalidCropKind(Good::Wood))
        );

        // 4. Animal placement legal split & illegal mixed species
        let ok_animals = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::AnimalPlacement {
                allocations: vec![(0, Animal::Sheep, 2), (1, Animal::Sheep, 1)],
                slot_capacities: vec![(0, 2, None), (1, 4, Some(Animal::Sheep))],
                expected_total: 3,
            },
        };
        assert!(validate_detail_submission(&ok_animals).is_ok());

        let bad_animals = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::AnimalPlacement {
                allocations: vec![(1, Animal::Boar, 1)],
                slot_capacities: vec![(1, 4, Some(Animal::Sheep))],
                expected_total: 1,
            },
        };
        assert_eq!(
            validate_detail_submission(&bad_animals),
            Err(DetailRejectionReason::MixedAnimalSpeciesInSlot {
                slot_id: 1,
                existing: Animal::Sheep,
                attempted: Animal::Boar,
            })
        );

        // 5. Rooms & Renovation legal & illegal max tier
        let ok_room = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::RoomsAndRenovation {
                is_renovation: false,
                target_tiles: vec![5],
                adjacency_satisfied: true,
                required_costs: vec![(Good::Wood, 5), (Good::Reed, 2)],
                supply: sample_supply(),
                already_max_house_tier: false,
            },
        };
        assert!(validate_detail_submission(&ok_room).is_ok());

        let bad_reno = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::RoomsAndRenovation {
                is_renovation: true,
                target_tiles: vec![],
                adjacency_satisfied: true,
                required_costs: vec![(Good::Clay, 2), (Good::Reed, 1)],
                supply: sample_supply(),
                already_max_house_tier: true,
            },
        };
        assert_eq!(
            validate_detail_submission(&bad_reno),
            Err(DetailRejectionReason::AlreadyMaxHouseTier)
        );

        // 6. Feeding legal & illegal balance
        let ok_feed = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::Feeding {
                food_needed: 4,
                food_paid: 3,
                begging_cards_taken: 1,
                available_food: 3,
            },
        };
        assert!(validate_detail_submission(&ok_feed).is_ok());

        let bad_feed = DetailSubmission {
            actor: DetailActorSource::HumanUi,
            generated_by_simple_details: false,
            payload: DetailPayload::Feeding {
                food_needed: 4,
                food_paid: 2,
                begging_cards_taken: 1,
                available_food: 3,
            },
        };
        assert_eq!(
            validate_detail_submission(&bad_feed),
            Err(DetailRejectionReason::InvalidFeedingBalance {
                needed: 4,
                covered: 3
            })
        );
    }

    #[test]
    fn free_action_dry_run_is_read_only_and_enforces_timing_and_undo() {
        let supply = sample_supply();
        let before = supply.clone();
        let spec = FreeActionSpec {
            card_id: "M01".to_string(),
            input_good: Good::Grain,
            input_amount: 1,
            output_good: Good::Food,
            output_amount: 2,
            allowed_timing: FreeActionTiming::AnytimeDuringTurn,
            current_timing: FreeActionTiming::HarvestFeeding,
            reversible_after_reveal: false,
        };
        let outcome = dry_run_free_action(&spec, &supply, false).expect("dry-run passes");
        assert_eq!(supply, before, "dry-run must not mutate input supply");
        assert_eq!(outcome.resulting_supply.get(Good::Grain), 1);
        assert_eq!(outcome.resulting_supply.get(Good::Food), 5);

        // Illegal undo after hidden reveal
        assert_eq!(
            dry_run_free_action(&spec, &supply, true),
            Err(DetailRejectionReason::IllegalUndoAfterReveal)
        );

        // Illegal opponent-turn activation
        let mut bad_timing = spec;
        bad_timing.current_timing = FreeActionTiming::OpponentTurn;
        assert_eq!(
            dry_run_free_action(&bad_timing, &supply, false),
            Err(DetailRejectionReason::InvalidActivationTiming {
                allowed: FreeActionTiming::AnytimeDuringTurn,
                actual: FreeActionTiming::OpponentTurn,
            })
        );
    }

    #[test]
    fn cpu_candidate_filter_and_observation_boundary_audit() {
        let ok = DetailSubmission {
            actor: DetailActorSource::CpuSearch,
            generated_by_simple_details: true,
            payload: DetailPayload::Feeding {
                food_needed: 4,
                food_paid: 4,
                begging_cards_taken: 0,
                available_food: 5,
            },
        };
        let bad = DetailSubmission {
            actor: DetailActorSource::CpuSearch,
            generated_by_simple_details: true,
            payload: DetailPayload::Feeding {
                food_needed: 4,
                food_paid: 5,
                begging_cards_taken: 0,
                available_food: 3,
            },
        };
        let filtered = filter_cpu_candidates(&[bad, ok.clone(), ok], 1);
        assert_eq!(filtered.len(), 1);

        let clean_obs = ObservationVisibilityAudit {
            hidden_opponent_hand_cards: 0,
            internal_seed_exposed: false,
            future_round_order_exposed: false,
        };
        assert!(audit_ai_observation_boundary(&clean_obs).is_ok());

        let leaky_obs = ObservationVisibilityAudit {
            hidden_opponent_hand_cards: 2,
            internal_seed_exposed: false,
            future_round_order_exposed: false,
        };
        assert!(audit_ai_observation_boundary(&leaky_obs).is_err());
    }
}
