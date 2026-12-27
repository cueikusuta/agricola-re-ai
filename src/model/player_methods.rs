//! `impl Player` methods including resource/cost substitution planning.
//! Split from `src/model.rs` with no behavior changes.

use super::*;

impl Player {
    pub fn new(id: usize, food: u32) -> Self {
        let mut farm = vec![Cell::default(); FARM_CELLS];
        farm[0].tile = Tile::Room;
        farm[5].tile = Tile::Room;
        Self {
            id,
            family: 2,
            newborns: 0,
            house: House::Wood,
            supply: Supply {
                food,
                ..Supply::default()
            },
            farm,
            pastures: vec![],
            pet: None,
            fences: BTreeSet::new(),
            fences_paid: 0,
            improvements: vec![],
            played_cards: vec![],
            work_phase_used_spaces: BTreeSet::new(),
            cookery_lesson_turn: CookeryLessonTurnActivity::default(),
            card_points: 0,
            bonus_points: 0,
            animal_acquisition_bonus_points: 0,
            animal_acquisition_bonus_fired: BTreeSet::new(),
            pasture_capacity_bonus: 0,
            free_fence_wood: 0,
            improvement_wood_discount: 0,
            wooden_room_cost: None,
            room_material_cost: None,
            major_stone_discount_by_rooms: false,
            stone_cost_discount: 0,
            stone_room_cost_discount: 0,
            extra_housing: 0,
            bassinet_first_occupied_used: false,
            has_sleeping_corner: false,
            has_homekeeper: false,
            has_conservator: false,
            first_renovation_stone: None,
            renovation_reed_discount: 0,
            begging: 0,
            future_building_site: false,
            palisade_perimeter_fences: false,
            perimeter_fence_wood_substitutions: 0,
            unused_space_food_exemptions: 0,
            free_outer_edge_fences: false,
            free_field_fences_once: false,
            timber_shingle_maker: false,
            has_discarded_from_hand: false,
            sheep_gained_excluding_breeding: 0,
            boars_gained_pending_convert: 0,
            sheep_converted_to_food: false,
            e085_food_on_card: 0,
            must_have_empty_stable_pasture: false,
            must_have_empty_pasture: 0,
            prohibit_hand_discard: false,
            orthogonal_adjacent_wood: false,
            field_goods_before_final_harvest: None,
            vegetable_only_fields: BTreeSet::new(),
            round_space_deliveries: BTreeMap::new(),
            feeding_discount_per_person: 0,
            work_phase_farmyard_goods_placed: 0,
            card_animal_holdings: Vec::new(),
            card_fields: Vec::new(),
            feeding_phases_completed: 0,
            pasture_without_stable_bonus: 0,
            lawn_fertilizer_size_one: false,
            unfenced_stable_bonus: 0,
            c089_stable_master: false,
            pasture_with_stable_bonus: 0,
            extra_sow_crop_per_field: 0,
            granted_sow_actions: 0,
            sheep_breeding_requirement: None,
            cost_substitutions: Vec::new(),
            granted_actions: Vec::new(),
            card_play_rounds: BTreeMap::new(),
            renovation_forbidden: false,
            card_housing_latches: BTreeSet::new(),
            stables_removed_from_stock: 0,
            last_sow_payload: None,
            special_ops: crate::card_special_ops::CardSpecialOpsState::default(),
            alternative_action_rules: Vec::new(),
            major_access_rules: Vec::new(),
            occupation_cost_substitutions: Vec::new(),
            room_construction_cost_rules: Vec::new(),
            room_renovation_triggers: Vec::new(),
            before_pay_occupation_rules: Vec::new(),
            board_space_occ_payment_rules: Vec::new(),
            space_scoped_discounts: Vec::new(),
            flexible_cost_substitutions: Vec::new(),
            sow_yield_delta: 0,
            field_tile_food_cost_per_tile: 0,
            c108_next_harvest_skip: crate::field_crop_batch3_ops::C108NextHarvestSkip::default(),
            c024_next_harvest_family_growth: false,
            round_gated_gain_rules: Vec::new(),
            same_good_accumulation_rules: Vec::new(),
            per_animal_gained_rules: Vec::new(),
            accumulation_threshold_rules: Vec::new(),
            action_prohibitions: Vec::new(),
            conditional_housing_rules: Vec::new(),
            temporary_housing_rules: Vec::new(),
            cost_waivers: Vec::new(),
            future_delivery_windows: crate::future_delivery_ops::FutureDeliveryWindowState::default(
            ),
            round_start_plans: crate::future_delivery_ops::RoundStartPlanState::default(),
            action_timing_rules: Vec::new(),
            played_card_rounds: BTreeMap::new(),
            field_sow_special: crate::field_sow_special_ops::FieldSowSpecialState::default(),
            under_crop_overlay: Default::default(),
            e148_reserved_spaces: BTreeSet::new(),
            frame_builder_substitution: false,
        }
    }

    pub(super) fn c108_skip_is_unarmed(
        skip: &crate::field_crop_batch3_ops::C108NextHarvestSkip,
    ) -> bool {
        !skip.armed
    }

    // D117 is the only grouped wood-to-food substitution on improvements.
    // Its typed registration keeps it separate from one-for-one rules.
    pub(crate) fn wood_expert_discount(&self, scope: CostSubstitutionScope) -> bool {
        scope == CostSubstitutionScope::ImprovementCost
            && self
                .flexible_cost_substitutions
                .iter()
                .any(|rule| rule.source_card == "D117")
    }

    /// E060 Working Gloves ratio rules active for occupation costs.
    pub(crate) fn e060_gloves_rules(
        &self,
    ) -> Vec<&crate::alt_action_access::OccupationCostSubstitution> {
        self.occupation_cost_substitutions
            .iter()
            .filter(|r| {
                r.card_id == "E060" && r.food_covered_per_unit > 0 && r.max_units_per_play > 0
            })
            .collect()
    }

    /// Resolve a post-discount cost map using either an explicit player-chosen
    /// [`CostSubstitutionPlan`] (`Some(plan)`) or the deterministic automatic
    /// shortfall-only fallback (`None`).
    ///
    /// When `plan` is `Some(plan)`:
    /// - Every entry must have `amount > 0` and `material_from != material_to`.
    /// - Duplicate `(material_from, material_to)` pairs are rejected.
    /// - Total substituted units per `material_from` must not exceed the base cost
    ///   of `material_from` (no chained substitutions).
    /// - Each entry must be authorized by active `CostSubstitutionRule`s for `scope`
    ///   without exceeding their `max_per_action` caps.
    /// - Resulting net payment must be affordable from `self.supply`.
    pub fn resolve_cost_with_substitution_plan(
        &self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
        plan: Option<&CostSubstitutionPlan>,
    ) -> Result<BTreeMap<Good, u32>, String> {
        let Some(plan) = plan else {
            return self
                .resolve_cost_with_substitutions_auto(scope, base_costs)
                .ok_or_else(|| "insufficient goods to pay cost".to_string());
        };
        let mut actual_payment: BTreeMap<Good, u32> = base_costs
            .iter()
            .filter(|(_, &amount)| amount > 0)
            .map(|(&good, &amount)| (good, amount))
            .collect();
        // E060 ratio handling intercepts before the 1:1 loop only for a
        // pure ratio plan: scope is OccupationCost, the player owns Working
        // Gloves, and every entry is Food -> building good WITHOUT a 1:1
        // CostSubstitutionRule for the same pair. Amount is then food
        // covered (1 or 2), paid as 1 building resource per entry. A plan
        // containing any 1:1-authorized pair (e.g. A028 Forest School:
        // Food -> Wood) is resolved by the 1:1 loop below, so adding E060
        // never reinterprets or rejects a legitimate 1:1 plan, including
        // amounts above 2.
        let gloves = if scope == CostSubstitutionScope::OccupationCost {
            self.e060_gloves_rules()
        } else {
            Vec::new()
        };
        let pure_ratio_plan = !plan.substitutions.is_empty()
            && !gloves.is_empty()
            && scope == CostSubstitutionScope::OccupationCost
            && plan.substitutions.iter().all(|e| {
                e.material_from == Good::Food
                    && gloves
                        .iter()
                        .any(|r| r.allowed_resources.contains(&e.material_to))
                    && !self.cost_substitutions.iter().any(|r| {
                        r.scope == scope
                            && r.material_from == e.material_from
                            && r.material_to == e.material_to
                    })
                    && !(self.wood_expert_discount(scope)
                        && e.material_from == Good::Wood
                        && e.material_to == Good::Food)
            });
        if pure_ratio_plan {
            let mut base_remaining = actual_payment.clone();
            let mut covered_food: u32 = 0;
            let mut substituted_units: u32 = 0;
            let mut seen_pairs = BTreeSet::<(Good, Good)>::new();
            for entry in &plan.substitutions {
                if entry.amount == 0 {
                    return Err("cost substitution amount must be positive".into());
                }
                if entry.material_from == entry.material_to {
                    return Err("cost substitution source and target goods must differ".into());
                }
                if !seen_pairs.insert((entry.material_from, entry.material_to)) {
                    return Err("duplicate cost substitution pair in plan".into());
                }
                if entry.material_from != Good::Food
                    || !gloves
                        .iter()
                        .any(|r| r.allowed_resources.contains(&entry.material_to))
                {
                    return Err(format!(
                        "no active {:?} substitution rule allows {:?} -> {:?}",
                        scope, entry.material_from, entry.material_to
                    ));
                }
                let rule = gloves
                    .iter()
                    .find(|r| r.allowed_resources.contains(&entry.material_to))
                    .expect("gloves rule");
                if entry.amount > rule.food_covered_per_unit {
                    return Err("E060 substitution exceeds 2 food per building resource".into());
                }
                let base_food = base_remaining.get(&Good::Food).copied().unwrap_or(0);
                if entry.amount > base_food {
                    return Err(format!(
                        "cannot substitute {} food: only {} food in base cost",
                        entry.amount, base_food
                    ));
                }
                substituted_units = substituted_units.checked_add(1).ok_or("overflow")?;
                if substituted_units > rule.max_units_per_play {
                    return Err(
                        "E060 substitution exceeds 1 building resource per occupation".into(),
                    );
                }
                covered_food = covered_food.checked_add(entry.amount).ok_or("overflow")?;
                base_remaining.insert(Good::Food, base_food - entry.amount);
                actual_payment.remove(&Good::Food);
                if base_food - entry.amount > 0 {
                    actual_payment.insert(Good::Food, base_food - entry.amount);
                }
                let to_entry = actual_payment.entry(entry.material_to).or_default();
                *to_entry = to_entry
                    .checked_add(1)
                    .ok_or("cost substitution payment overflow")?;
            }
            let _ = covered_food;
            for (&good, &needed) in &actual_payment {
                if self.supply.get(good) < needed {
                    return Err(format!(
                        "insufficient {good:?} to pay cost: need {needed}, have {}",
                        self.supply.get(good)
                    ));
                }
            }
            return Ok(actual_payment);
        }
        if !plan.substitutions.is_empty() {
            let mut base_remaining = actual_payment.clone();
            let mut rule_remaining: Vec<Option<u32>> = self
                .cost_substitutions
                .iter()
                .map(|r| r.max_per_action)
                .collect();
            let mut seen_pairs = BTreeSet::<(Good, Good)>::new();
            for entry in &plan.substitutions {
                if entry.amount == 0 {
                    return Err("cost substitution amount must be positive".into());
                }
                if entry.material_from == entry.material_to {
                    return Err("cost substitution source and target goods must differ".into());
                }
                if !seen_pairs.insert((entry.material_from, entry.material_to)) {
                    return Err("duplicate cost substitution pair in plan".into());
                }
                let base_avail = base_remaining
                    .get(&entry.material_from)
                    .copied()
                    .unwrap_or(0);
                if entry.amount > base_avail {
                    return Err(format!(
                        "cannot substitute {} {:?}: only {} {:?} in base cost",
                        entry.amount, entry.material_from, base_avail, entry.material_from
                    ));
                }
                let grouped_wood = self.wood_expert_discount(scope)
                    && entry.material_from == Good::Wood
                    && entry.material_to == Good::Food;
                let mut needed = entry.amount;
                let mut matched_any = grouped_wood;
                if grouped_wood {
                    needed = needed.saturating_sub(2);
                } else {
                    for (idx, rule) in self.cost_substitutions.iter().enumerate() {
                        if rule.scope != scope
                            || rule.material_from != entry.material_from
                            || rule.material_to != entry.material_to
                        {
                            continue;
                        }
                        matched_any = true;
                        match rule_remaining[idx] {
                            None => {
                                needed = 0;
                                break;
                            }
                            Some(rem) => {
                                let take = needed.min(rem);
                                rule_remaining[idx] = Some(rem - take);
                                needed -= take;
                                if needed == 0 {
                                    break;
                                }
                            }
                        }
                    }
                }
                if !matched_any {
                    return Err(format!(
                        "no active {:?} substitution rule allows {:?} -> {:?}",
                        scope, entry.material_from, entry.material_to
                    ));
                }
                if needed > 0 {
                    return Err(format!(
                        "cost substitution {:?} -> {:?} exceeds active per-action cap",
                        entry.material_from, entry.material_to
                    ));
                }
                base_remaining.insert(entry.material_from, base_avail - entry.amount);
                let cur_from = actual_payment
                    .get(&entry.material_from)
                    .copied()
                    .unwrap_or(0);
                let new_from = cur_from - entry.amount;
                if new_from == 0 {
                    actual_payment.remove(&entry.material_from);
                } else {
                    actual_payment.insert(entry.material_from, new_from);
                }
                let to_entry = actual_payment.entry(entry.material_to).or_default();
                *to_entry = to_entry
                    .checked_add(if grouped_wood { 1 } else { entry.amount })
                    .ok_or_else(|| "cost substitution payment overflow".to_string())?;
            }
        }
        for (&good, &needed) in &actual_payment {
            let avail = self.supply.get(good);
            if avail < needed {
                return Err(format!(
                    "insufficient {good:?} to pay cost: need {needed}, have {avail}"
                ));
            }
        }
        Ok(actual_payment)
    }

    /// Enumerate all legal, deterministic [`CostSubstitutionPlan`]s for `base_costs`
    /// under `scope`, `self.cost_substitutions`, and `self.supply`.
    pub fn enumerate_cost_substitution_plans(
        &self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Vec<CostSubstitutionPlan> {
        let mut plans = Vec::new();
        let empty = CostSubstitutionPlan::default();
        if self
            .resolve_cost_with_substitution_plan(scope, base_costs, Some(&empty))
            .is_ok()
        {
            plans.push(empty);
        }
        // Collect unique (material_from, material_to) pairs applicable to `scope` and `base_costs`.
        let mut pairs = BTreeSet::<(Good, Good)>::new();
        for rule in &self.cost_substitutions {
            if rule.scope == scope
                && rule.material_from != rule.material_to
                && base_costs.get(&rule.material_from).copied().unwrap_or(0) > 0
            {
                pairs.insert((rule.material_from, rule.material_to));
            }
        }
        if self.wood_expert_discount(scope) && base_costs.get(&Good::Wood).copied().unwrap_or(0) > 0
        {
            pairs.insert((Good::Wood, Good::Food));
        }
        let pair_list: Vec<(Good, Good)> = pairs.into_iter().collect();
        if pair_list.is_empty() {
            // No 1:1 pairs: still append E060 ratio plans (gloves-only
            // owners have no 1:1 pairs, so DFS would be skipped entirely).
            let mut out = plans;
            if scope == CostSubstitutionScope::OccupationCost {
                let food_cost = base_costs.get(&Good::Food).copied().unwrap_or(0);
                if food_cost > 0 {
                    for rule in self.e060_gloves_rules() {
                        for &good in &rule.allowed_resources {
                            if self.supply.get(good) == 0 {
                                continue;
                            }
                            for covered in 1..=rule.food_covered_per_unit.min(food_cost) {
                                let plan = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                                    material_from: Good::Food,
                                    material_to: good,
                                    amount: covered,
                                }]);
                                if self
                                    .resolve_cost_with_substitution_plan(
                                        scope,
                                        base_costs,
                                        Some(&plan),
                                    )
                                    .is_ok()
                                    && !out.contains(&plan)
                                {
                                    out.push(plan);
                                }
                            }
                        }
                    }
                }
            }
            return out;
        }
        // (E060 ratio plans are appended after the 1:1 DFS below.)
        struct EnumerateDfsCtx<'a> {
            player: &'a Player,
            scope: CostSubstitutionScope,
            base_costs: &'a BTreeMap<Good, u32>,
            pairs: &'a [(Good, Good)],
            base_rem: BTreeMap<Good, u32>,
            current: Vec<CostSubstitutionEntry>,
            out: Vec<CostSubstitutionPlan>,
        }
        fn dfs(ctx: &mut EnumerateDfsCtx<'_>, idx: usize) {
            if idx == ctx.pairs.len() {
                if !ctx.current.is_empty() {
                    let candidate = CostSubstitutionPlan::new(ctx.current.clone());
                    if ctx
                        .player
                        .resolve_cost_with_substitution_plan(
                            ctx.scope,
                            ctx.base_costs,
                            Some(&candidate),
                        )
                        .is_ok()
                    {
                        ctx.out.push(candidate);
                    }
                }
                return;
            }
            // Branch 0: do not use pair `idx`.
            dfs(ctx, idx + 1);
            let (from, to) = ctx.pairs[idx];
            let rem_from = ctx.base_rem.get(&from).copied().unwrap_or(0);
            let cap_sum: u32 = ctx
                .player
                .cost_substitutions
                .iter()
                .filter(|r| r.scope == ctx.scope && r.material_from == from && r.material_to == to)
                .fold(0u32, |acc, r| match r.max_per_action {
                    None => u32::MAX,
                    Some(c) => acc.saturating_add(c),
                });
            let max_amt = if from == Good::Wood
                && to == Good::Food
                && ctx.player.wood_expert_discount(ctx.scope)
            {
                rem_from.min(2)
            } else {
                rem_from.min(cap_sum).min(ctx.player.supply.get(to))
            };
            for amt in 1..=max_amt {
                ctx.base_rem.insert(from, rem_from - amt);
                ctx.current.push(CostSubstitutionEntry {
                    material_from: from,
                    material_to: to,
                    amount: amt,
                });
                dfs(ctx, idx + 1);
                ctx.current.pop();
                ctx.base_rem.insert(from, rem_from);
            }
        }
        let base_rem: BTreeMap<Good, u32> = base_costs
            .iter()
            .filter(|(_, &v)| v > 0)
            .map(|(&g, &v)| (g, v))
            .collect();
        let mut ctx = EnumerateDfsCtx {
            player: self,
            scope,
            base_costs,
            pairs: &pair_list,
            base_rem,
            current: Vec::new(),
            out: plans,
        };
        dfs(&mut ctx, 0);
        let mut out = ctx.out;
        if scope == CostSubstitutionScope::OccupationCost {
            let food_cost = base_costs.get(&Good::Food).copied().unwrap_or(0);
            if food_cost > 0 {
                for rule in self.e060_gloves_rules() {
                    for &good in &rule.allowed_resources {
                        if self.supply.get(good) == 0 {
                            continue;
                        }
                        for covered in 1..=rule.food_covered_per_unit.min(food_cost) {
                            let plan = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                                material_from: Good::Food,
                                material_to: good,
                                amount: covered,
                            }]);
                            if self
                                .resolve_cost_with_substitution_plan(scope, base_costs, Some(&plan))
                                .is_ok()
                                && !out.contains(&plan)
                            {
                                out.push(plan);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Resolve a post-discount cost map using active `CostSubstitutionRule`s for `scope`.
    ///
    /// Primary `material_from` goods are paid from `self.supply` first; any shortfall is
    /// covered by matching rules using remaining `material_to` supply without double-spending
    /// goods already committed to primary costs or earlier substitutions. Returns `None` if
    /// the cost cannot be paid in full.
    pub fn resolve_cost_with_substitutions(
        &self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Option<BTreeMap<Good, u32>> {
        self.resolve_cost_with_substitutions_auto(scope, base_costs)
    }

    fn resolve_cost_with_substitutions_auto(
        &self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Option<BTreeMap<Good, u32>> {
        let wood_expert = self.wood_expert_discount(scope);
        let gloves_auto =
            scope == CostSubstitutionScope::OccupationCost && !self.e060_gloves_rules().is_empty();
        if self.cost_substitutions.is_empty() && !wood_expert && !gloves_auto {
            return base_costs
                .iter()
                .all(|(&good, &amount)| self.supply.get(good) >= amount)
                .then(|| base_costs.clone());
        }
        let mut remaining_supply = self.supply.clone();
        let mut actual_payment = BTreeMap::<Good, u32>::new();
        let mut shortfalls = BTreeMap::<Good, u32>::new();
        // E060 auto fallback: if food shortfall remains after all 1:1 rules,
        // let 1 building resource cover up to 2 food (see tail handling).
        for (&good, &amount) in base_costs {
            if amount == 0 {
                continue;
            }
            let avail = remaining_supply.get(good);
            let primary = amount.min(avail);
            if primary > 0 {
                remaining_supply.set(good, avail - primary);
                *actual_payment.entry(good).or_default() += primary;
            }
            if amount > primary {
                shortfalls.insert(good, amount - primary);
            }
        }
        for (missing_good, mut shortfall) in shortfalls {
            if wood_expert && missing_good == Good::Wood && remaining_supply.food > 0 {
                // Printed food was reserved above. Pay the single extra food
                // here without discarding any other applicable substitutions.
                remaining_supply.pay(Good::Food, 1).ok()?;
                let food = actual_payment.entry(Good::Food).or_default();
                *food = food.checked_add(1)?;
                shortfall = shortfall.saturating_sub(2);
            }
            for rule in &self.cost_substitutions {
                if rule.scope != scope || rule.material_from != missing_good {
                    continue;
                }
                let avail = remaining_supply.get(rule.material_to);
                let cap = rule.max_per_action.unwrap_or(u32::MAX);
                let used = shortfall.min(avail).min(cap);
                if used > 0 {
                    remaining_supply.set(rule.material_to, avail - used);
                    let entry = actual_payment.entry(rule.material_to).or_default();
                    *entry = entry.checked_add(used)?;
                    shortfall -= used;
                }
                if shortfall == 0 {
                    break;
                }
            }
            if shortfall > 0 && missing_good == Good::Food && gloves_auto {
                // E060: 1 building resource covers up to 2 missing food.
                for rule in self.e060_gloves_rules() {
                    let mut units_left = rule.max_units_per_play;
                    for &good in &rule.allowed_resources {
                        if shortfall == 0 || units_left == 0 {
                            break;
                        }
                        if remaining_supply.get(good) > 0 {
                            remaining_supply.set(good, remaining_supply.get(good) - 1);
                            let e = actual_payment.entry(good).or_default();
                            *e = e.checked_add(1)?;
                            let covered = shortfall.min(rule.food_covered_per_unit);
                            shortfall -= covered;
                            units_left -= 1;
                        }
                    }
                    if shortfall == 0 {
                        break;
                    }
                }
            }
            if shortfall > 0 {
                return None;
            }
        }
        Some(actual_payment)
    }

    /// Pay `base_costs` from `self.supply`, applying either an explicit
    /// [`CostSubstitutionPlan`] or the automatic shortfall-only fallback.
    pub fn pay_with_substitution_plan(
        &mut self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
        plan: Option<&CostSubstitutionPlan>,
    ) -> Result<(), String> {
        let resolved = self.resolve_cost_with_substitution_plan(scope, base_costs, plan)?;
        for (good, amount) in resolved {
            self.supply.pay(good, amount)?;
        }
        Ok(())
    }

    /// Pay `base_costs` from `self.supply`, applying any active cost-substitution rules
    /// matching `scope`.
    pub fn pay_with_substitutions(
        &mut self,
        scope: CostSubstitutionScope,
        base_costs: &BTreeMap<Good, u32>,
    ) -> Result<(), String> {
        self.pay_with_substitution_plan(scope, base_costs, None)
    }

    /// Total fence segments affordable from wood, free fence wood, and any active
    /// `FenceBuilding` cost substitutions (e.g. A016 Rammed Clay: clay for wood).
    pub fn fence_material_budget(&self) -> u32 {
        let mut budget = self.supply.wood.saturating_add(self.free_fence_wood);
        if self.cost_substitutions.is_empty() {
            return budget;
        }
        let mut remaining_supply = self.supply.clone();
        remaining_supply.wood = 0;
        for rule in &self.cost_substitutions {
            if rule.scope != CostSubstitutionScope::FenceBuilding
                || rule.material_from != Good::Wood
            {
                continue;
            }
            let avail = remaining_supply.get(rule.material_to);
            let cap = rule.max_per_action.unwrap_or(u32::MAX);
            let usable = avail.min(cap);
            if usable > 0 {
                remaining_supply.set(rule.material_to, avail - usable);
                budget = budget.saturating_add(usable);
            }
        }
        budget
    }

    /// Schedule one delivery on a future round space for a played card
    /// (`place_on_round_spaces`). Rounds past the last one (14) are dropped
    /// and zero-amount goods are not stored, so nothing is ever scheduled
    /// for a round that never starts or grants nothing.
    pub fn schedule_round_space_delivery(
        &mut self,
        round: u8,
        card_id: &str,
        payload: RoundSpacePayload,
    ) {
        if round == 0 || round > 14 {
            return;
        }
        if matches!(
            payload,
            RoundSpacePayload::Good { amount: 0, .. } | RoundSpacePayload::Animal { amount: 0, .. }
        ) {
            return;
        }
        if payload == RoundSpacePayload::Stable && self.stables_budget_used() >= 4 {
            return;
        }
        self.round_space_deliveries
            .entry(round)
            .or_default()
            .push(RoundSpaceDelivery {
                card_id: card_id.to_owned(),
                payload,
                action: None,
            });
    }

    // A stable may be built by the placement itself or by an A015/D089 answer
    // inside its continuation. Both paths compare with the same pre-placement
    // ledger, so resuming a scan cannot grant a second copy for that move.
    pub(crate) fn award_stable_build_round_good(
        &mut self,
        before: &Player,
        round: u8,
        card_id: &str,
        effect: &crate::cards::CardEffect,
    ) {
        use crate::cards::CardEffect;
        let (good, amount, rounds) = match *effect {
            CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { amount, rounds } => {
                (Good::Food, amount, rounds)
            }
            CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces {
                good,
                amount,
                rounds,
            } => (good, amount, rounds),
            _ => return,
        };
        let payload = RoundSpacePayload::Good { good, amount };
        if !before.played_cards.iter().any(|id| id == card_id)
            || self.occupied_stables() <= before.occupied_stables()
        {
            return;
        }
        let copies = |player: &Player, target: u8| {
            player
                .round_space_deliveries
                .get(&target)
                .into_iter()
                .flatten()
                .filter(|entry| {
                    entry.card_id == card_id && entry.payload == payload && entry.action.is_none()
                })
                .count()
        };
        for offset in 1..=rounds {
            let Some(target) = round.checked_add(offset).filter(|&target| target <= 14) else {
                break;
            };
            if copies(self, target) == copies(before, target) {
                self.schedule_round_space_delivery(target, card_id, payload);
            }
        }
    }

    /// Record the owner's pre-round choice for an optional round-start card
    /// effect (A090/B097/B135/C064; see
    /// `future_delivery_ops::RoundStartPlanChoice`). The round-start
    /// dispatcher cannot pause for a decision (PR #385 finding (c)), so the
    /// choice is set before the round opens and consumed by the card's
    /// round-start handler. Recording again for the same card and round
    /// overwrites the previous choice.
    pub fn record_round_start_plan(
        &mut self,
        card_id: &str,
        round: u8,
        choice: crate::future_delivery_ops::RoundStartPlanChoice,
    ) {
        self.round_start_plans
            .plans_by_card_and_round
            .entry(card_id.to_owned())
            .or_default()
            .insert(round, choice);
    }

    /// Take (consume) the recorded choice for `card_id` at `round`, if any.
    /// The consumed entry is removed so a stale plan can never repeat in a
    /// later round; plans for other rounds and cards stay untouched.
    pub fn take_round_start_plan(
        &mut self,
        card_id: &str,
        round: u8,
    ) -> Option<crate::future_delivery_ops::RoundStartPlanChoice> {
        let by_card = &mut self.round_start_plans.plans_by_card_and_round;
        let choice = by_card
            .get_mut(card_id)
            .and_then(|rounds| rounds.remove(&round));
        if by_card.get(card_id).is_some_and(|rounds| rounds.is_empty()) {
            by_card.remove(card_id);
        }
        choice
    }

    /// Reserve material belonging to the player. Unlike ordinary scheduled
    /// grants, goods are removed from stock at placement time. The round must
    /// still be in the future, and a stable must exist in the owner's supply.
    /// Failure leaves both stock and the schedule unchanged.
    pub fn reserve_round_space_delivery(
        &mut self,
        current_round: u8,
        round: u8,
        card_id: &str,
        payload: RoundSpacePayload,
    ) -> Result<(), String> {
        if round <= current_round || round > 14 || card_id.is_empty() {
            return Err("invalid future round reservation".into());
        }
        match payload {
            RoundSpacePayload::Good { good, amount } => {
                if amount == 0 {
                    return Err("zero-sized reservation".into());
                }
                self.supply.pay(good, amount)?;
            }
            RoundSpacePayload::Stable if self.stables_budget_used() >= 4 => {
                return Err("no stable in supply".into());
            }
            _ => {}
        }
        self.schedule_round_space_delivery(round, card_id, payload);
        Ok(())
    }

    /// Reserve an owned piece together with the action to offer on its round.
    pub fn reserve_round_space_action(
        &mut self,
        current_round: u8,
        round: u8,
        card_id: &str,
        payload: RoundSpacePayload,
        action: RoundSpaceAction,
    ) -> Result<(), String> {
        Self::check_round_space_action(payload, &action)?;
        self.reserve_round_space_delivery(current_round, round, card_id, payload)?;
        self.round_space_deliveries
            .get_mut(&round)
            .and_then(|entries| entries.last_mut())
            .expect("successful reservation inserted an entry")
            .action = Some(action);
        Ok(())
    }

    /// Place a bank-supplied grant and its action on a future round.
    pub fn schedule_round_space_grant_action(
        &mut self,
        current_round: u8,
        round: u8,
        card_id: &str,
        payload: RoundSpacePayload,
        action: RoundSpaceAction,
    ) -> Result<(), String> {
        Self::check_round_space_action(payload, &action)?;
        if round <= current_round
            || round > 14
            || card_id.is_empty()
            || matches!(
                payload,
                RoundSpacePayload::Good { amount: 0, .. }
                    | RoundSpacePayload::Animal { amount: 0, .. }
            )
            || matches!(payload, RoundSpacePayload::Stable)
        {
            return Err("invalid bank-supplied round-space grant".into());
        }
        self.schedule_round_space_delivery(round, card_id, payload);
        self.round_space_deliveries
            .get_mut(&round)
            .and_then(|entries| entries.last_mut())
            .expect("valid grant inserted an entry")
            .action = Some(action);
        Ok(())
    }

    pub(super) fn check_round_space_action(
        payload: RoundSpacePayload,
        action: &RoundSpaceAction,
    ) -> Result<(), String> {
        let compatible = matches!(
            (&payload, &action),
            (RoundSpacePayload::Stable, RoundSpaceAction::BuildStable)
                | (RoundSpacePayload::Room, RoundSpaceAction::BuildRoom { .. })
                | (RoundSpacePayload::FieldTile, RoundSpaceAction::Plow { .. })
                | (
                    RoundSpacePayload::Good { .. } | RoundSpacePayload::Marker,
                    RoundSpaceAction::ChooseAction { .. }
                )
        );
        if !compatible
            || matches!(&action, RoundSpaceAction::ChooseAction { options } if options.is_empty())
        {
            return Err("incompatible round-space payload and action".into());
        }
        Ok(())
    }

    /// Built stables, pieces reserved on round spaces, and E148 stables
    /// reserved on action spaces all consume the four-piece supply.
    pub fn stables_committed(&self) -> usize {
        self.occupied_stables()
            + self
                .round_space_deliveries
                .values()
                .flatten()
                .filter(|entry| entry.payload == RoundSpacePayload::Stable)
                .count()
            + self.e148_reserved_spaces.len()
    }
    /// Unbuilt stables currently available in the player's personal supply
    /// (`4 - stables_budget_used()`; E148 reservations isolate their stables
    /// from every other build path through this count).
    pub fn available_stables(&self) -> usize {
        self.stables_remaining_in_stock()
    }

    /// Total stables accounted for against the personal 4-stable limit:
    /// built stables + future-round reserved stables + stables permanently
    /// removed from stock (`docs/vocab-design/fence-stable-livestock-six-cards.md` D-4).
    pub fn stables_budget_used(&self) -> usize {
        self.stables_committed() + self.stables_removed_from_stock
    }

    /// Personal stock stables still available to build, reserve, or remove.
    pub fn stables_remaining_in_stock(&self) -> usize {
        4usize.saturating_sub(self.stables_budget_used())
    }

    /// Permanently remove `count` stables from the player's personal stock
    /// (`D-4`). Fails closed without mutating state if fewer than `count`
    /// stables remain in stock.
    pub fn remove_stables_from_stock(&mut self, count: usize) -> Result<(), String> {
        if self.stables_budget_used().saturating_add(count) > 4 {
            return Err("not enough stables in personal stock".into());
        }
        self.stables_removed_from_stock += count;
        Ok(())
    }

    /// Return built stables on `cells` from the farmyard back to the player's
    /// personal supply, optionally granting `gain_per_stable` per returned
    /// stable (`D-4` / §5.5).
    ///
    /// Atomic and fail-closed: rejects invalid/duplicate cells, cells without
    /// a stable, unenclosed stables currently holding an animal, or any
    /// removal that would leave a pasture over capacity.
    pub fn return_stables_to_supply(
        &mut self,
        cells: &[usize],
        gain_per_stable: Option<(Good, u32)>,
    ) -> Result<usize, String> {
        if cells.is_empty() {
            return Ok(0);
        }
        let mut candidate = self.clone();
        let mut seen = BTreeSet::new();
        for &cell in cells {
            if cell >= FARM_CELLS {
                return Err("stable cell index out of range".into());
            }
            if !seen.insert(cell) {
                return Err("duplicate stable cell".into());
            }
            if !candidate.farm[cell].stable {
                return Err("cell has no stable to return".into());
            }
            if candidate.farm[cell].stable_animal.is_some() {
                return Err("cannot return an unenclosed stable holding an animal".into());
            }
            candidate.farm[cell].stable = false;
        }
        for pasture in &candidate.pastures {
            if pasture.quantity > candidate.pasture_capacity(pasture) {
                return Err("returning stable would exceed pasture capacity".into());
            }
        }
        if let Some((good, amount)) = gain_per_stable {
            let total = amount.saturating_mul(cells.len() as u32);
            if total > 0 {
                candidate.supply.gain(good, total);
            }
        }
        *self = candidate;
        Ok(cells.len())
    }

    pub(super) fn usize_is_zero(n: &usize) -> bool {
        *n == 0
    }
    /// Keep LOG_VERSION=5 `state_hash` stable for games where no card has
    /// granted bonus points yet: `bonus_points` is omitted from
    /// serialization while zero, so old fixtures and pre-B132 replays hash
    /// identically once the field stays unused.
    pub(super) fn bonus_points_is_zero(p: &i32) -> bool {
        *p == 0
    }

    pub(super) fn fences_paid_is_zero(f: &u32) -> bool {
        *f == 0
    }

    /// Total number of fence materials currently committed from the 15-fence
    /// personal supply (built fences on the farm plus fences paid to cards).
    pub fn fence_budget_used(&self) -> usize {
        self.fences.len().saturating_add(self.fences_paid as usize)
    }

    /// Whether a proposed final layout can coexist with pieces already spent.
    pub(crate) fn fence_layout_fits(&self, built_count: usize) -> bool {
        built_count.saturating_add(self.fences_paid as usize) <= 15
    }

    /// Remaining fence pieces available from the 15-fence personal supply.
    pub fn fence_materials_remaining(&self) -> u32 {
        15usize.saturating_sub(self.fence_budget_used()) as u32
    }

    /// Pay `amount` fence pieces from the player's 15-fence personal supply.
    pub fn pay_fence_materials(&mut self, amount: u32) -> Result<(), String> {
        if self.fence_materials_remaining() < amount {
            return Err("not enough fence materials remaining".into());
        }
        self.fences_paid = self
            .fences_paid
            .checked_add(amount)
            .ok_or("fences_paid overflow")?;
        Ok(())
    }

    pub fn rooms(&self) -> usize {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Room))
            .count()
    }
    /// Count physical field tiles placed on the 15-cell farmyard (excludes virtual card fields).
    pub fn farm_fields(&self) -> usize {
        self.farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count()
    }
    /// Sum `counts_as_fields` across all virtual card fields (`V14_CARD_AS_FIELD`).
    pub fn card_field_count(&self) -> usize {
        self.card_fields
            .iter()
            .map(|cf| cf.counts_as_fields())
            .sum()
    }
    /// Total goods currently sitting on virtual card fields.
    pub fn total_card_field_goods(&self) -> u32 {
        self.card_fields.iter().map(|cf| cf.total_goods()).sum()
    }
    /// Whether wheat is growing on this player's farm or virtual card fields.
    /// Unplanted grain in supply does not qualify.
    pub(crate) fn has_growing_wheat_field(&self) -> bool {
        self.farm.iter().any(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1..,
                }
            )
        }) || self
            .card_fields
            .iter()
            .any(|field| field.crop_total(crate::card_field::CardFieldCrop::Grain) > 0)
    }

    pub fn fields(&self) -> usize {
        self.farm_fields() + self.card_field_count()
    }
    /// Pay the mandatory per-field-tile food cost latched by C037
    /// 人工丘の集落 for one newly placed field tile. Returns Ok(()) without
    /// touching the supply when no such card is in play; otherwise the
    /// cost is validated through the shared foundation gate
    /// (`validate_field_tile_food_gate`) and deducted, or the placement is
    /// refused outright when the owner cannot pay.
    pub fn pay_field_tile_food_cost(&mut self) -> Result<(), String> {
        if self.field_tile_food_cost_per_tile == 0 {
            return Ok(());
        }
        let remaining = crate::field_and_unused_space_triggers::validate_field_tile_food_gate(
            self.supply.food,
            self.field_tile_food_cost_per_tile,
            1,
        )
        .map_err(|err| format!("field tile requires food payment (C037): {err:?}"))?;
        self.supply.food = remaining;
        Ok(())
    }

    /// Plow one field on the first valid empty tile.
    /// Returns Ok(()) on success, Err if no valid spot.
    pub fn plow_field(&mut self) -> Result<(), String> {
        // Find first empty tile that can be a field (adjacent to existing farm field or any if no farm fields)
        let has_fields = self.farm_fields() > 0;
        for i in 0..FARM_CELLS {
            if matches!(self.farm[i].tile, Tile::Empty)
                && !self.farm[i].stable
                && (!has_fields
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(self.farm[j].tile, Tile::Field { .. })))
            {
                self.pay_field_tile_food_cost()?;
                self.farm[i].tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
                return Ok(());
            }
        }
        Err("no valid field spot".into())
    }
    pub fn occupied_stables(&self) -> usize {
        self.farm.iter().filter(|c| c.stable).count()
    }
    /// `(crops, animals)` currently on this player's farmyard: crops sown on
    /// farm fields, and animals in pastures, stables and the house pet slot.
    /// Card-local zones (`card_animal_holdings`, `card_fields`) are excluded.
    /// Used by B140 to detect goods newly placed by a worker action; moves
    /// between farmyard spaces leave both totals unchanged.
    pub fn farmyard_goods_count(&self) -> (u32, u32) {
        let crops = self
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { crop: Some(_), .. }))
            .count() as u32;
        let pasture_animals: u32 = self
            .pastures
            .iter()
            .filter(|p| p.animal.is_some())
            .map(|p| p.quantity)
            .sum();
        let stable_animals: u32 = self
            .farm
            .iter()
            .filter(|c| c.stable_animal.is_some())
            .map(|c| 1 + c.stable_extra)
            .sum();
        let animals = pasture_animals + stable_animals + u32::from(self.pet.is_some());
        (crops, animals)
    }
    /// Number of fields holding at least one planted vegetable standing
    /// after a sow resolves: farmyard field tiles plus virtual card
    /// fields (counted per sown slot). Used by D058 Gritter, which pays
    /// per vegetable field including ones sown by the triggering action.
    pub fn vegetable_field_count(&self) -> usize {
        let farm = self
            .farm
            .iter()
            .filter(|c| {
                matches!(
                    c.tile,
                    Tile::Field {
                        crop: Some(Crop::Vegetable),
                        remaining: 1..
                    }
                )
            })
            .count();
        let card = self
            .card_fields
            .iter()
            .map(|field| {
                field
                    .slots
                    .iter()
                    .filter(|slot| {
                        slot.is_some_and(|p| {
                            p.crop == crate::card_field::CardFieldCrop::Vegetable
                                && p.remaining >= 1
                        })
                    })
                    .count()
            })
            .sum::<usize>();
        farm + card
    }
    pub fn animal_count(&self, kind: Animal) -> u32 {
        let in_pastures: u32 = self
            .pastures
            .iter()
            .filter(|p| p.animal == Some(kind))
            .map(|p| p.quantity)
            .sum();
        in_pastures
            + self
                .farm
                .iter()
                .filter(|c| c.stable_animal == Some(kind))
                .count() as u32
            + self
                .farm
                .iter()
                .filter(|c| c.stable_animal == Some(kind))
                .map(|c| c.stable_extra)
                .sum::<u32>()
            + self
                .card_animal_holdings
                .iter()
                .flat_map(|holding| holding.animals.iter())
                .filter(|a| **a == kind)
                .count() as u32
            + u32::from(self.pet == Some(kind))
    }
    /// Remove animals in pasture order, without changing the enclosures.
    /// A shortage leaves all livestock unchanged. Other housing is not
    /// touched by this pasture-only operation.
    pub fn remove_animals(&mut self, kind: Animal, count: u32) -> Result<(), String> {
        if count == 0 {
            return Ok(());
        }
        let available = self
            .pastures
            .iter()
            .filter(|pasture| pasture.animal == Some(kind))
            .fold(0u32, |total, pasture| {
                total.saturating_add(pasture.quantity)
            });
        if available < count {
            return Err("not enough animals to remove".into());
        }

        let mut remaining = count;
        for pasture in &mut self.pastures {
            if pasture.animal != Some(kind) {
                continue;
            }
            let take = remaining.min(pasture.quantity);
            pasture.quantity -= take;
            remaining -= take;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
            if remaining == 0 {
                break;
            }
        }
        Ok(())
    }
    /// Total animals on this farm, all species combined (card holdings,
    /// pastures, unfenced stables and the pet).
    pub fn animal_total(&self) -> u32 {
        [Animal::Sheep, Animal::Boar, Animal::Cattle]
            .into_iter()
            .map(|kind| self.animal_count(kind))
            .sum()
    }
    pub fn pasture_capacity(&self, p: &Pasture) -> u32 {
        let stables = p.cells.iter().filter(|&&i| self.farm[i].stable).count();
        let base = if self.lawn_fertilizer_size_one && p.cells.len() == 1 {
            3u32.saturating_mul(1u32 << stables)
        } else {
            (2 * p.cells.len() as u32).saturating_mul(1u32 << stables)
        };
        let bonus = if stables == 0 {
            self.pasture_without_stable_bonus
        } else {
            self.pasture_with_stable_bonus
        };
        let capacity = base
            .saturating_add(bonus)
            .saturating_add(self.pasture_capacity_bonus);
        if !self.card_fields.is_empty() && self.b072_field(p).is_some() {
            capacity.saturating_sub(p.cells.len() as u32)
        } else {
            capacity
        }
    }

    pub(crate) fn b072_field(&self, p: &Pasture) -> Option<&crate::card_field::CardField> {
        let key = format!("B072-pasture-{}", p.id);
        self.card_fields.iter().find(|cf| cf.spec.card_id == key)
    }

    /// A complete rebuild can renumber pastures. Keep each B072 field on
    /// the same farm spaces; never reassign it to the pasture that happens
    /// to inherit the old ID. Split/removal has no established card ruling.
    pub(crate) fn rebind_b072_fields(&self, rebuilt: &mut Self) -> Result<(), String> {
        for field in &mut rebuilt.card_fields {
            let Some(id) = field.spec.card_id.strip_prefix("B072-pasture-") else {
                continue;
            };
            let id: u8 = id.parse().map_err(|_| "invalid B072 pasture field ID")?;
            let previously_sown = self
                .pastures
                .iter()
                .find(|pasture| pasture.id == id)
                .ok_or("B072 field has no original pasture")?;
            let same_pasture = rebuilt
                .pastures
                .iter()
                .find(|pasture| previously_sown.has_same_cells(&pasture.cells))
                .ok_or("fencing cannot change the boundaries of a B072 field")?;
            field.spec.card_id = format!("B072-pasture-{}", same_pasture.id);
        }
        Ok(())
    }

    pub(crate) fn can_sow_b072(&self, p: &Pasture) -> bool {
        if !(1..=2).contains(&p.cells.len()) || !self.played_cards.iter().any(|id| id == "B072") {
            return false;
        }
        match self.b072_field(p) {
            Some(field) => field.empty_slots() > 0,
            None => {
                p.quantity
                    <= self
                        .pasture_capacity(p)
                        .saturating_sub(p.cells.len() as u32)
            }
        }
    }
    /// How many animals one unfenced stable can hold: 1 by the base rule,
    /// raised per stable by E012 家畜の寝床. The C089 厩の親方 bonus applies
    /// to exactly one unfenced stable (see `unfenced_stable_cell_capacity`).
    pub fn unfenced_stable_capacity(&self) -> u32 {
        1 + self.unfenced_stable_bonus
    }
    /// The farm cell of the single unfenced stable enhanced by C089, if the
    /// card is latched: the first unfenced stable (farm order) that already
    /// holds animals of one type, else the first empty unfenced stable.
    /// `None` when C089 is not in play or no unfenced stable exists. The
    /// choice is derived live from board state, so fencing the enhanced
    /// stable into a pasture ends its enhancement.
    pub fn c089_chosen_stable_cell(&self) -> Option<usize> {
        if !self.c089_stable_master {
            return None;
        }
        let unfenced = |i: usize, c: &Cell| {
            c.stable && matches!(c.tile, Tile::Empty)
        };
        self.farm
            .iter()
            .position(|c| unfenced(0, c) && c.stable_animal.is_some())
            .or_else(|| {
                self.farm
                    .iter()
                    .position(|c| unfenced(0, c) && c.stable_animal.is_none())
            })
    }
    /// Capacity of one unfenced stable cell: the C089-chosen stable holds up
    /// to 3 animals of one type (plus any E012 bonus); every other unfenced
    /// stable keeps the normal capacity. Fenced (pasture) cells are not
    /// unfenced stables and return the normal capacity.
    pub fn unfenced_stable_cell_capacity(&self, cell: usize) -> u32 {
        let base = self.unfenced_stable_capacity();
        if self.c089_chosen_stable_cell() == Some(cell) {
            base.max(3)
        } else {
            base
        }
    }
    /// Sheep required for one sheep birth in the breeding phase: 2 by the
    /// base rule, 1 while E084 ドリーの母 is played.
    pub fn sheep_breeding_threshold(&self) -> u32 {
        self.sheep_breeding_requirement.unwrap_or(2)
    }
    /// Number of harvest sites that will yield their final unit of this crop.
    pub(crate) fn fields_with_last_crop(&self, kind: Crop) -> u32 {
        let farm = self.farm.iter().filter(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(crop),
                    remaining: 1,
                } if crop == kind
            )
        });
        let card_crop = match kind {
            Crop::Grain => crate::card_field::CardFieldCrop::Grain,
            Crop::Vegetable => crate::card_field::CardFieldCrop::Vegetable,
        };
        let card_fields = self
            .card_fields
            .iter()
            .flat_map(|field| field.slots.iter().flatten())
            .filter(|planting| planting.crop == card_crop && planting.remaining == 1);
        (farm.count() + card_fields.count()) as u32
    }

    pub fn total_crop(&self, kind: Crop) -> u32 {
        let in_supply = match kind {
            Crop::Grain => self.supply.grain,
            Crop::Vegetable => self.supply.vegetable,
        };
        in_supply
            + self
                .farm
                .iter()
                .map(|c| match c.tile {
                    Tile::Field {
                        crop: Some(x),
                        remaining,
                    } if x == kind => remaining as u32,
                    _ => 0,
                })
                .sum::<u32>()
            + self
                .card_fields
                .iter()
                .map(|cf| {
                    let target = match kind {
                        Crop::Grain => crate::card_field::CardFieldCrop::Grain,
                        Crop::Vegetable => crate::card_field::CardFieldCrop::Vegetable,
                    };
                    cf.crop_total(target)
                })
                .sum::<u32>()
    }
    /// A085 Homekeeper: returns 1 if the player has the Homekeeper occupation
    /// and has at least one clay or stone room orthogonally adjacent to both
    /// a field and a pasture. Only one such room counts.
    pub fn homekeeper_extra_capacity(&self) -> u8 {
        if !self.has_homekeeper {
            return 0;
        }
        for (i, cell) in self.farm.iter().enumerate() {
            if matches!(cell.tile, Tile::Room) && self.house != House::Wood {
                let neighbors = neighbors(i);
                let has_field = neighbors
                    .iter()
                    .any(|&j| matches!(self.farm[j].tile, Tile::Field { .. }));
                let has_pasture = neighbors
                    .iter()
                    .any(|&j| matches!(self.farm[j].tile, Tile::Pasture { .. }));
                if has_field && has_pasture {
                    return 1;
                }
            }
        }
        0
    }

    /// D-3 (`docs/vocab-design/housing-and-renovation-exceptions.md`): single source of
    /// truth for person-housing capacity, combining built rooms, permanent bonuses
    /// (`extra_housing`), live room bonuses, and active card-housing latches
    /// (`card_housing_latches`). Distinct from [`Self::rooms`], which counts physical
    /// room tiles for renovation cost and end-game scoring.
    pub fn housing_capacity(&self) -> usize {
        let rooms = self.rooms();
        // Bunk Beds turn four rooms into room for five people. A fifth
        // physical room already provides that space; this is not a sixth bed.
        let house_capacity = if rooms == 4 && self.played_cards.iter().any(|id| id == "C010") {
            5
        } else {
            rooms
        };
        house_capacity
            + usize::from(self.extra_housing)
            + usize::from(self.homekeeper_extra_capacity())
            + self.card_housing_latches.len()
            + usize::from(self.e085_counts_as_room())
    }

    /// E085 皮なめし職人 (Master Tanner): live 「食料＝部屋数で1人用の部屋」 check.
    /// The printed text is a present-tense condition (「…部屋の数と同じになり次第、
    /// このカードは人物1人が住める部屋になる」), so the card counts as a room only
    /// while the food on it equals the physical room count; the threshold is
    /// re-reached after building more rooms (the BGA wiki reading). Compares
    /// against `rooms()` (physical Room tiles), not the card's own room.
    pub fn e085_counts_as_room(&self) -> bool {
        self.e085_food_on_card > 0
            && self.e085_food_on_card == self.rooms() as u32
            && self.played_cards.iter().any(|id| id == "E085")
    }

    /// D-4: latch `card_id` as an active card-housing slot (idempotent).
    pub fn grant_card_housing(&mut self, card_id: &str) {
        self.card_housing_latches.insert(card_id.to_owned());
    }

    /// D-4: remove `card_id` from active card-housing latches (e.g. expiring card housing).
    pub fn revoke_card_housing(&mut self, card_id: &str) -> bool {
        self.card_housing_latches.remove(card_id)
    }
}
