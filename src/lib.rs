pub mod accum_hetero_ops;
pub mod accum_space_ops;
pub mod accumulation_mixed_pile;
pub mod action_space_condition_triggers;
pub mod action_timing_ops;
pub mod alt_action_access;
pub mod anytime_free_action_ops;
pub mod api;
pub mod b137_wholesaler_ops;
pub mod benchmark;
pub mod bonus_category_ops;
pub mod bonus_ledger_replay_ops;
pub mod bonus_point_decision_ops;
pub mod bonus_scoring_ops;
pub mod breeding;
pub mod bureaucrat_scoring_ops;
pub mod card_animal_hold;
pub mod card_counter_ops;
pub mod card_effect_meta;
pub mod card_effect_special_ops;
pub mod card_events;
pub mod card_field;
pub mod card_fields;
pub mod card_play_order_ops;
pub mod card_pool;
pub mod card_special_ops;
pub mod card_stack;
pub mod card_storage;
pub mod card_zones;
pub mod cards;
pub mod construction_cost_pipeline;
pub mod d156_retail_dealer_ops;
pub mod dataset_split;
pub mod decision_budget;
pub mod draft;
pub mod draft_ai;
pub mod draft_convention_ops;
pub mod draft_game;
pub mod draft_harness_timeout_ops;
pub mod draft_persistence_ops;
pub mod draft_pool_gate_ops;
pub mod draft_save_restore_ops;
pub mod draft_timeout_harness;
pub mod e040_bee_statue_ops;
pub mod engine;
pub mod episode_data;
pub mod eval_harness;
pub mod evaluation;
pub mod exit_student;
pub mod exit_teacher_dataset;
pub mod farm_accum_vocab_ops;
pub mod farm_and_bake_ops;
pub mod farm_geometry;
pub mod fence_and_stable_triggers;
pub mod fence_mixed_payment_ops;
pub mod field_and_unused_space_triggers;
pub mod field_crop_batch2_ops;
pub mod field_crop_batch3_ops;
pub mod field_crop_batch4_ops;
pub mod field_crop_ops;
pub mod field_gain_and_occupation_cost_ops;
pub mod field_sow_occ_ops;
pub mod field_sow_special_ops;
pub mod future_delivery_ops;
pub mod future_round_policy_ops;
pub mod future_round_reservation_ops;
pub mod game_clock;
pub mod gumbel_root;
pub mod gumbel_sequential_halving;
pub mod harvest;
pub mod harvest_breeding_and_extra_actions;
pub mod harvest_conversion_ops;
pub mod harvest_window_and_adjacency;
pub mod hints;
pub mod housing_family_exceptions_ops;
pub mod improvement_acquisition_rules;
pub mod infoset_card_tracker;
pub mod interrupt_decision_queue;
pub mod interrupt_queue;
pub mod ismcts;
pub mod legal_action_api;
pub mod legal_detail_api;
pub mod mass_eval_harness;
pub mod mcts;
pub mod mcts_puct;
pub mod model;
pub mod move_budget_governor;
pub mod non_harvest_round_end;
pub mod non_harvest_round_end_ops;
pub mod on_play_conditional_gains;
pub mod on_play_immediate_ops;
pub mod on_play_real_actions;
#[cfg(test)]
mod other_player_interrupt_a128_scenario_tests;
#[cfg(test)]
mod other_player_interrupt_a150_scenario_tests;
pub mod other_player_interrupt_ops;
pub mod other_player_interrupt_t3_ops;
pub mod other_player_reactions;
pub mod other_player_space_reaction_ops;
pub mod pass_left_extra_ops;
pub mod pass_left_farm_ops;
pub mod pass_left_immediate_ops;
pub mod pass_left_special_ops;
pub mod payment_plan;
pub mod pending;
pub mod persistent_effects;
pub mod player_targeting;
pub mod policy;
pub mod post_play_destination;
pub mod pre_occ_exchange;
pub mod predicate_expr;
pub mod puct_ablation;
pub mod puct_eval_scale_ops;
pub mod puct_teacher_labels;
pub mod registry;
pub mod repeat_plow_policy_ops;
pub mod return_home_and_round_end_ops;
pub mod returning_home;
pub mod room_and_renovation_triggers;
pub mod room_renovation_events;
pub mod round_boundary;
pub mod round_boundary_action_channel;
pub mod rule_invariants;
pub mod score;
pub mod seat_rotation_eval;
pub mod sow_hooks;
pub mod sow_lifecycle_hooks;
pub mod space_accum;
pub mod space_resource_transfer_ops;
pub mod space_subaction_triggers;
pub mod space_transfer_group_a_ops;
pub mod space_transfer_group_bc1_ops;
pub mod space_transfer_group_c2_ops;
pub mod space_transfer_group_d_ops;
pub mod space_transfer_group_de_ops;
pub mod special_field_unified_ops;
pub mod stock_threshold_ops;
pub mod stone_house_bonus_ops;
pub mod strict_budget_guard;
pub mod synergy_eval;
pub mod trigger_phase;
pub mod turn_flow_ops;
pub mod turn_flow_windows;
pub mod undeployed_person_ops;
pub mod v05_v10_turn_flow_guard;
pub mod validation;
pub mod verification;
pub mod vocab_ext_ops;
pub mod web;
pub mod work_phase_end_triggers;
pub mod worker_movement_ops;
pub mod worker_placement_ops;
pub mod worker_placement_t3_ops;
pub mod worker_relocation;

#[cfg(feature = "perf-count-alloc")]
pub mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Counts heap allocations/bytes. Only used in the dedicated allocation
    /// run; timing runs use the plain build and the `System` allocator.
    ///
    /// The counters are thread-local: `cargo test` runs test threads in
    /// parallel, and a process-global counter would make any measured window
    /// depend on which unrelated tests happen to allocate concurrently. The
    /// counting allocator itself stays process-wide (one `#[global_allocator]`),
    /// but each thread tallies only its own allocations, so a test that
    /// measures `allocation_count()` before/after a call measures that call
    /// alone regardless of parallel siblings.
    struct CountingAllocator;

    thread_local! {
        static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
        static ALLOCATED_BYTES: Cell<u64> = const { Cell::new(0) };
    }

    // Process-wide totals for `perf_baseline`, which is single-threaded per
    // measurement but reads the counters from the main thread.
    static TOTAL_ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
    static TOTAL_ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);

    unsafe impl GlobalAlloc for CountingAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            ALLOCATIONS.with(|c| c.set(c.get() + 1));
            ALLOCATED_BYTES.with(|c| c.set(c.get() + layout.size() as u64));
            TOTAL_ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            TOTAL_ALLOCATED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            ALLOCATIONS.with(|c| c.set(c.get() + 1));
            ALLOCATED_BYTES.with(|c| c.set(c.get() + new_size as u64));
            TOTAL_ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            TOTAL_ALLOCATED_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    #[global_allocator]
    static GLOBAL: CountingAllocator = CountingAllocator;

    /// Allocations made by the calling thread since thread start.
    pub fn allocation_count() -> u64 {
        ALLOCATIONS.with(|c| c.get())
    }
    /// Bytes allocated by the calling thread since thread start.
    pub fn allocated_byte_count() -> u64 {
        ALLOCATED_BYTES.with(|c| c.get())
    }
    /// Process-wide allocation total (all threads).
    pub fn total_allocation_count() -> u64 {
        TOTAL_ALLOCATIONS.load(Ordering::Relaxed)
    }
    /// Process-wide allocated-byte total (all threads).
    pub fn total_allocated_byte_count() -> u64 {
        TOTAL_ALLOCATED_BYTES.load(Ordering::Relaxed)
    }
    pub const INSTRUMENTED: bool = true;
}

#[cfg(not(feature = "perf-count-alloc"))]
pub mod counting {
    pub fn allocation_count() -> u64 {
        0
    }
    pub fn allocated_byte_count() -> u64 {
        0
    }
    pub const INSTRUMENTED: bool = false;
}

pub mod c_cooking_and_bundle_ops;
pub mod c_harvest_and_round_ops;
pub mod d_harvest_and_fence_ops;
pub mod d_round_and_cooking_ops;
pub mod d_stone_and_trigger_ops;
pub mod d_well_and_truffle_ops;
pub mod e_action_and_build_ops;
pub mod e_future_round_ops;
pub mod exit_student_gate;
pub mod future_round_place_ops;
pub mod harvest_and_trigger_ops;
pub mod harvest_exchange_ops;
pub mod multi_type_card_ops;
pub mod multiplayer_and_pass_ops;
pub mod special_rule_cards_ops;
pub use model::{Config, Game, Observation};
pub mod accum_and_barter_ops;
pub mod card_action_space_ops;
pub mod cd_special_and_renovate_ops;
pub mod end_scoring_c031_c033_ops;
pub mod future_round_goods_ops;
pub mod hard_cluster_2_ops;
pub mod hard_cluster_4_ops;
pub mod hard_cluster_5_ops;
pub mod hard_cluster_6_ops;
pub mod hard_cluster_7_ops;
pub mod multi_type_hearth_ops;
pub mod post_action_purchase_ops;
pub mod scoring_and_pair_ops;
pub mod space_use_extra_action_ops;
pub mod stone_house_and_alt_ops;
pub mod threshold_and_cache_ops;
pub mod trigger_bonus_ops;

// Temporary CI diagnostic (removed before merge): report panicking tests as
// workflow-command annotations so failing test names are visible in CI.
#[cfg(target_os = "linux")]
#[used]
#[link_section = ".init_array"]
static B103_DIAG_INIT_LIB: extern "C" fn() = b103_diag_init_lib;

#[cfg(target_os = "linux")]
extern "C" fn b103_diag_init_lib() {
    std::panic::set_hook(Box::new(|info| {
        let name = std::thread::current().name().unwrap_or("?").to_string();
        let msg = format!("{} {}", name, info).replace('\n', "%0A");
        println!("::error title=panicdiag::{}", msg);
    }));
}
