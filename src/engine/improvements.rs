//! Major/minor improvement affordability, discounts, and purchase helpers.
//! Split from `src/engine.rs` with no behavior changes.

use super::*;

#[allow(dead_code)]
fn can_buy_simple(p: &Player, market: &[Improvement]) -> bool {
    market.iter().any(|&i| can_buy_major_item(p, i, market))
}

pub(super) fn can_buy(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    market: &[Improvement],
) -> bool {
    market
        .iter()
        .any(|&i| affordable_with_cards(defs, p, i, false) || can_exchange_fireplace_for(p, i))
}

/// Printed cost of a major improvement with the owner's discounts applied.
/// Shared with A095 釣り師's granted Major-or-Minor action, whose candidate
/// list shows the same discounted price the Major Improvement space charges.
pub(crate) fn major_cost(p: &Player, i: Improvement) -> Vec<(Good, u32)> {
    apply_global_major_discounts(p, i.cost())
}

fn apply_global_major_discounts(p: &Player, cost: Vec<(Good, u32)>) -> Vec<(Good, u32)> {
    let clay_discount = if p.played_cards.iter().any(|id| id == "C122") {
        1
    } else {
        0
    };
    cost.into_iter()
        .map(|(good, amount)| {
            (
                good,
                match good {
                    Good::Wood => amount.saturating_sub(p.improvement_wood_discount),
                    Good::Clay => amount.saturating_sub(clay_discount),
                    Good::Stone => {
                        let bonus = if p.major_stone_discount_by_rooms {
                            p.rooms().saturating_sub(2) as u32
                        } else {
                            0
                        };
                        amount.saturating_sub(p.stone_cost_discount.saturating_add(bonus))
                    }
                    _ => amount,
                },
            )
        })
        .collect()
}

pub(super) fn major_cost_with_cards(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
) -> Result<Vec<(Good, u32)>> {
    // E109 Braid Maker: the Basketry override (1 reed + 1 stone) is the
    // printed alternative cost of building the workshop, so it prices the
    // improvement on both the Minor and the Major Improvement action
    // (spec contract E109-basketry-via-major-action). The override is
    // still consulted only when some played card sets one; cards with a
    // None override keep the printed cost on the major action as before.
    let base = match crate::cards::major_via_minor_cost_override_for_defs(defs, &p.played_cards, i)?
    {
        Some((override_cost, crate::cards::MajorCostOverrideMode::Fixed)) => {
            return Ok(override_cost);
        }
        Some((override_cost, crate::cards::MajorCostOverrideMode::Override)) => override_cost,
        None => i.cost(),
    };
    let _ = via_minor;
    let scoped_discounts = crate::cards::scoped_major_discounts_for_defs(defs, &p.played_cards, i);
    let after_scoped = if scoped_discounts.is_empty() {
        base
    } else {
        base.into_iter()
            .map(|(good, amount)| {
                let d = scoped_discounts
                    .iter()
                    .find_map(|&(g, n)| (g == good).then_some(n))
                    .unwrap_or(0);
                (good, amount.saturating_sub(d))
            })
            .collect()
    };
    Ok(apply_global_major_discounts(p, after_scoped))
}

pub(crate) fn payable_major_cost_with_cards(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
) -> Result<Option<BTreeMap<Good, u32>>> {
    let base: BTreeMap<Good, u32> = major_cost_with_cards(defs, p, i, via_minor)?
        .into_iter()
        .collect();
    let payer = crate::cards::payer_before_improvement_cost(defs, p)?;
    Ok(payer.resolve_cost_with_substitutions(
        crate::model::CostSubstitutionScope::ImprovementCost,
        &base,
    ))
}

#[allow(dead_code)]
fn payable_major_cost_with_plan(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
    plan: Option<&crate::model::CostSubstitutionPlan>,
) -> Result<BTreeMap<Good, u32>> {
    payable_major_cost_with_plan_on_space(defs, p, i, via_minor, plan, None)
}

#[allow(dead_code)]
pub(crate) fn major_improvement_cost_on_space_for_e123(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
    active_space: Option<Space>,
) -> Result<BTreeMap<Good, u32>> {
    major_improvement_cost_on_space(defs, p, i, via_minor, active_space)
}

pub(crate) fn major_improvement_cost_on_space(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
    active_space: Option<Space>,
) -> Result<BTreeMap<Good, u32>> {
    let base = major_cost_with_cards(defs, p, i, via_minor)?
        .into_iter()
        .collect();
    Ok(if p.space_scoped_discounts.is_empty() {
        base
    } else {
        crate::field_sow_occ_ops::apply_space_scoped_discounts(
            &base,
            &p.space_scoped_discounts,
            active_space,
            crate::field_sow_occ_ops::DiscountTarget::ImprovementCost,
        )
    })
}

fn payable_major_cost_with_plan_on_space(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
    plan: Option<&crate::model::CostSubstitutionPlan>,
    active_space: Option<Space>,
) -> Result<BTreeMap<Good, u32>> {
    let costs = major_improvement_cost_on_space(defs, p, i, via_minor, active_space)?;
    p.resolve_cost_with_substitution_plan(
        crate::model::CostSubstitutionScope::ImprovementCost,
        &costs,
        plan,
    )
}

pub(crate) fn payable_major_cost(p: &Player, i: Improvement) -> Option<BTreeMap<Good, u32>> {
    let base: BTreeMap<Good, u32> = major_cost(p, i).into_iter().collect();
    p.resolve_cost_with_substitutions(crate::model::CostSubstitutionScope::ImprovementCost, &base)
}

// Discounted affordability, shared with the detail policies so a space the
// engine considers legal (can_buy uses the same math) always admits a detail.
pub(crate) fn affordable_with_cards(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    i: Improvement,
    via_minor: bool,
) -> bool {
    matches!(
        payable_major_cost_with_cards(defs, p, i, via_minor),
        Ok(Some(_))
    )
}

pub(crate) fn affordable(p: &Player, i: Improvement) -> bool {
    affordable_with_cards(&[], p, i, false)
}

pub(super) struct PurchaseArgs<'a> {
    pub(super) instant_bake: u32,
    pub(super) allocation: Option<&'a [BakeAllocation]>,
    pub(super) mode: PurchaseMode,
    pub(super) substitution_plan: Option<&'a crate::model::CostSubstitutionPlan>,
    pub(super) card_defs: &'a [crate::cards::CardDefinition],
    pub(super) via_minor: bool,
}

impl Game {
    pub(crate) fn payable_fireplace_options(
        &self,
        player: usize,
    ) -> Result<Vec<crate::pending::ImprovementOption>> {
        let mut options = Vec::new();
        let p = &self.public.players[player];
        for (index, &item) in self.public.improvement_market.iter().enumerate() {
            if !matches!(item, Improvement::Fireplace2 | Improvement::Fireplace3) {
                continue;
            }
            if let Some(mut cost) =
                payable_major_cost_with_cards(&self.card_set.definitions, p, item, false)?
            {
                cost.retain(|_, quantity| *quantity > 0);
                let costs_stone = cost.contains_key(&Good::Stone);
                options.push(crate::pending::ImprovementOption {
                    index,
                    improvement_id: item.id().into(),
                    cost,
                    costs_stone,
                });
            }
        }
        Ok(options)
    }

    pub(crate) fn buy_offered_major_improvement(
        &mut self,
        player_id: usize,
        offered: &[crate::pending::ImprovementOption],
        choice: usize,
        must_spend_stone: bool,
    ) -> Result<()> {
        let option = offered.get(choice).ok_or("invalid improvement index")?;
        if must_spend_stone && !option.costs_stone {
            return Err("chosen improvement must cost at least 1 stone".into());
        }
        let item = self
            .public
            .improvement_market
            .get(option.index)
            .copied()
            .ok_or("improvement unavailable")?;
        if item.id() != option.improvement_id {
            return Err("improvement market changed".into());
        }
        let p = &mut self.public.players[player_id];
        buy_improvement(
            p,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            &mut self.public.well_food_schedule,
            self.public.round,
            item,
            PurchaseArgs {
                instant_bake: 0,
                allocation: None,
                mode: PurchaseMode::Pay,
                substitution_plan: None,
                card_defs: &self.card_set.definitions,
                via_minor: false,
            },
        )?;
        // Granted improvement actions (PendingKind::ImprovementAction, the
        // Hollow Warden's offered purchase) are "build" events like any other:
        // E144 Wares Salesman fires when the built improvement converts a
        // building resource to food (Joinery/Pottery/Basketry).
        crate::card_events::trigger_wares_salesman_for_building_resources(
            &mut self.public.players,
            &self.card_set,
            crate::card_events::building_resources_converted_to_food_by_improvement(item),
            None,
        );
        // E156 粘土坑所有者: a granted-action build is a 「建設」 for
        // other players' Claypit Owner (printed cost).
        crate::card_events::trigger_claypit_owner_improvement(
            player_id,
            &mut self.public.players,
            &item.cost(),
        )?;
        // C137 炭焼き: a baking major build is a 「建設」 event for every
        // seat holding the card; the builder's own seat fires too.
        crate::card_events::trigger_charcoal_burner_for_major(&mut self.public.players, item)?;
        Ok(())
    }
}

/// Buy one major improvement at its printed cost, with no instant baking and
/// no Fireplace exchange. Used by A095 釣り師's granted "Major or Minor
/// Improvement" action, which reaches the market outside the Major Improvement
/// space: the market lookup, the discount rules (`major_cost`) and the Well's
/// delayed-food side effect are exactly the space path's, but the granted
/// action never bakes and cannot ask which Fireplace to exchange, so it always
/// pays the printed cost (`PurchaseMode::Pay`) instead of silently exchanging
/// an owned Fireplace the way the legacy `PurchaseMode::Auto` detail does.
pub(crate) fn buy_major_improvement(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    card_defs: &[crate::cards::CardDefinition],
) -> Result<()> {
    buy_improvement(
        p,
        market,
        delayed_well,
        well_food_schedule,
        round,
        item,
        PurchaseArgs {
            instant_bake: 0,
            allocation: None,
            mode: PurchaseMode::Pay,
            substitution_plan: None,
            card_defs,
            via_minor: false,
        },
    )
}

/// Buy a Major Improvement for an `on_play` real action grant (A139 / D002 / D003).
/// Handles cost payment, fireplace exchange logic, and well scheduling.
pub(crate) fn buy_major_for_on_play(
    game: &mut Game,
    player_id: usize,
    item: Improvement,
    mode: PurchaseMode,
) -> Result<Option<Improvement>> {
    let round = game.public.round;
    let player = game
        .public
        .players
        .get_mut(player_id)
        .ok_or_else(|| format!("invalid player id {player_id}"))?;
    let before_fireplaces: Vec<Improvement> = player
        .improvements
        .iter()
        .copied()
        .filter(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
        .collect();
    buy_improvement(
        player,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        &mut game.public.well_food_schedule,
        round,
        item,
        PurchaseArgs {
            instant_bake: 0,
            allocation: None,
            mode,
            substitution_plan: None,
            card_defs: &game.card_set.definitions,
            via_minor: false,
        },
    )?;
    let exchanged = if matches!(item, Improvement::Hearth4 | Improvement::Hearth5) {
        before_fireplaces
            .into_iter()
            .find(|fp| !player.improvements.contains(fp))
    } else {
        None
    };
    crate::card_events::trigger_wares_salesman_for_building_resources(
        &mut game.public.players,
        &game.card_set,
        crate::card_events::building_resources_converted_to_food_by_improvement(item),
        None,
    );
    // E156 粘土坑所有者: an on-play major build is a 「建設」 for
    // other players' Claypit Owner (printed cost).
    crate::card_events::trigger_claypit_owner_improvement(
        player_id,
        &mut game.public.players,
        &item.cost(),
    )?;
    // C137 炭焼き: a baking major build is a 「建設」 event for every
    // seat holding the card; the builder's own seat fires too.
    crate::card_events::trigger_charcoal_burner_for_major(&mut game.public.players, item)?;
    Ok(exchanged)
}

pub(super) fn buy_improvement(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
) -> Result<()> {
    buy_improvement_with_e123_stack(
        p,
        market,
        delayed_well,
        well_food_schedule,
        round,
        item,
        options,
        None,
        &mut Default::default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn buy_improvement_with_e123_stack(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
    active_space: Option<Space>,
    e123_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    buy_improvement_impl(
        p,
        market,
        delayed_well,
        well_food_schedule,
        round,
        item,
        options,
        active_space,
        e123_stacks,
    )
}

/// D026 大工の敷地 (Carpenter's Yard): build the two named major
/// improvements in one Major Improvement action. Both printed costs are
/// discounted per improvement and paid together, and each build runs the
/// same post-build hooks as a single purchase.
#[allow(clippy::too_many_arguments)]
pub(super) fn buy_major_pair(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    items: [Improvement; 2],
    substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
    card_defs: &[crate::cards::CardDefinition],
    e123_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    let [first, second] = items;
    if first == second {
        return Err("a pair build needs two different improvements".into());
    }
    if items.iter().any(|item| !market.contains(item)) {
        return Err("improvement unavailable".into());
    }
    let mut planning = p.clone();
    let mut item_costs: Vec<BTreeMap<Good, u32>> = Vec::with_capacity(items.len());
    for item in items {
        let credit = crate::cards::payer_before_improvement_cost(card_defs, &planning)?;
        let costs = major_improvement_cost_on_space(
            card_defs,
            &credit,
            item,
            false,
            Some(Space::MajorImprovement),
        )?;
        planning.supply = credit.supply.clone();
        item_costs.push(
            costs
                .into_iter()
                .filter(|(_, amount)| *amount > 0)
                .collect(),
        );
    }
    let mut base = BTreeMap::<Good, u32>::new();
    for costs in &item_costs {
        for (&good, &amount) in costs {
            *base.entry(good).or_default() += amount;
        }
    }
    let paid_costs = match planning.resolve_cost_with_substitution_plan(
        crate::model::CostSubstitutionScope::ImprovementCost,
        &base,
        substitution_plan,
    ) {
        Ok(costs) => {
            let mut supply = planning.supply.clone();
            let paid_from_card = crate::cards::per_card_generated::e123::try_pay_with_e123(
                e123_stacks,
                p,
                &mut supply,
                &costs,
            )?;
            if !paid_from_card {
                for (good, amount) in &costs {
                    supply.pay(*good, *amount)?;
                }
            }
            planning.supply = supply;
            costs
        }
        Err(error) => {
            let mut trial_supply = planning.supply.clone();
            if crate::cards::per_card_generated::e123::try_pay_with_e123(
                e123_stacks,
                p,
                &mut trial_supply,
                &base,
            )? {
                planning.supply = trial_supply;
                base
            } else {
                return Err(error);
            }
        }
    };
    p.supply = planning.supply;
    let paid_wood = paid_costs.get(&Good::Wood).copied().unwrap_or_default();
    crate::cards::per_card_generated::d074::record_payment(p, paid_wood);
    for item in items {
        if let Some(position) = market.iter().position(|&candidate| candidate == item) {
            market.remove(position);
        }
        p.improvements.push(item);
    }
    for (index, item) in items.into_iter().enumerate() {
        crate::trigger_phase::emit_after_improvement_event(item, true, &item_costs[index]);
        if item == Improvement::Well {
            for r in round + 1..=14u8.min(round.saturating_add(5)) {
                delayed_well.entry(r).or_default().push(p.id);
                well_food_schedule.entry(r).or_default().push(p.id);
            }
        }
        grant_after_improvement_printed_cost_gain(p, card_defs, &item.cost())?;
        grant_animals_after_major_improvement(p, card_defs)?;
        schedule_after_major_improvement(p, card_defs, round);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn buy_improvement_on_space_with_e123_stack(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
    active_space: Option<Space>,
    e123_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    buy_improvement_impl(
        p,
        market,
        delayed_well,
        well_food_schedule,
        round,
        item,
        options,
        active_space,
        e123_stacks,
    )
}

#[allow(clippy::too_many_arguments)]
fn buy_improvement_impl(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
    active_space: Option<Space>,
    e123_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    let PurchaseArgs {
        instant_bake,
        allocation,
        mode,
        substitution_plan,
        card_defs,
        via_minor,
    } = options;
    let pos = market
        .iter()
        .position(|&x| x == item)
        .ok_or("improvement unavailable")?;
    let is_hearth = matches!(item, Improvement::Hearth4 | Improvement::Hearth5);
    let d025_exchange = matches!(mode, PurchaseMode::ExchangeD025);
    let exchange = match mode {
        PurchaseMode::Pay => None,
        PurchaseMode::Auto if is_hearth => p
            .improvements
            .iter()
            .copied()
            .find(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3)),
        PurchaseMode::Auto => None,
        PurchaseMode::Exchange(old) => {
            if !is_hearth
                || !matches!(old, Improvement::Fireplace2 | Improvement::Fireplace3)
                || !p.improvements.contains(&old)
            {
                return Err("invalid Fireplace-to-Hearth exchange".into());
            }
            Some(old)
        }
        PurchaseMode::ExchangeD025 => {
            if !is_hearth {
                return Err("D025 can only be exchanged for a Cooking Hearth".into());
            }
            None
        }
    };
    let paid_supply = {
        let credit = crate::cards::payer_before_improvement_cost(card_defs, p)?;
        let mut supply = credit.supply.clone();
        let costs = if exchange.is_none() && !d025_exchange {
            let resolved = payable_major_cost_with_plan_on_space(
                card_defs,
                &credit,
                item,
                via_minor,
                substitution_plan,
                active_space,
            );
            let mut stack_paid = false;
            let costs = match resolved {
                Ok(costs) => costs,
                Err(err) => {
                    // E123 Resource Hoarder: the stack may cover the shortfall
                    // the personal supply cannot. Recompute the discounted
                    // base costs and let the stack test try them atomically;
                    // only when it cannot pay in full does the original
                    // substitution error stand.
                    let base = major_improvement_cost_on_space(
                        card_defs,
                        &credit,
                        item,
                        via_minor,
                        active_space,
                    )?;
                    let paid = base
                        .iter()
                        .filter(|(_, n)| **n > 0)
                        .map(|(g, n)| (*g, *n))
                        .collect::<std::collections::BTreeMap<_, _>>();
                    let mut trial_supply = supply.clone();
                    if crate::cards::per_card_generated::e123::try_pay_with_e123(
                        e123_stacks,
                        p,
                        &mut trial_supply,
                        &paid,
                    )
                    .map_err(|e: String| e)?
                    {
                        supply = trial_supply;
                        stack_paid = true;
                    } else {
                        return Err(err);
                    }
                    paid
                }
            };
            // E123 Resource Hoarder: popped top goods pay into the
            // already-discounted cost first; the remainder comes from the
            // personal supply. `try_pay_with_e123` is a no-op (returns
            // false) for owners without the card or a live stack.
            if !stack_paid {
                let paid_from_card = crate::cards::per_card_generated::e123::try_pay_with_e123(
                    e123_stacks,
                    p,
                    &mut supply,
                    &costs,
                )
                .map_err(|e: String| e)?;
                if !paid_from_card {
                    for (good, n) in &costs {
                        supply.pay(*good, *n)?;
                    }
                }
            }
            costs
        } else {
            BTreeMap::new()
        };
        (supply, costs)
    };
    let (paid_supply, paid_costs) = paid_supply;
    if let Some(old) = exchange {
        if substitution_plan.is_some_and(|plan| !plan.is_empty()) {
            return Err(
                "cost substitution is not applicable when exchanging a Fireplace for a Hearth"
                    .into(),
            );
        }
        let index = p
            .improvements
            .iter()
            .position(|&i| i == old)
            .expect("validated exchange");
        p.improvements.remove(index);
        market.push(old);
    }
    p.supply = paid_supply;
    let paid_wood = paid_costs.get(&Good::Wood).copied().unwrap_or_default();
    crate::cards::per_card_generated::d074::record_payment(p, paid_wood);
    market.remove(pos);
    p.improvements.push(item);
    // Emit V01 AfterImprovement trigger event for major improvements.
    crate::trigger_phase::emit_after_improvement_event(
        item,
        true, // is_major
        &paid_costs,
    );
    if item == Improvement::Well {
        for r in round + 1..=14u8.min(round.saturating_add(5)) {
            delayed_well.entry(r).or_default().push(p.id);
            well_food_schedule.entry(r).or_default().push(p.id);
        }
    }
    if (instant_bake > 0 || allocation.is_some_and(|a| !a.is_empty()))
        && !matches!(item, Improvement::ClayOven | Improvement::StoneOven)
    {
        return Err("only ovens grant immediate bake".into());
    }
    if let Some(plan) = allocation {
        bake_allocated(p, plan)?;
    } else {
        bake_bread(p, instant_bake)?;
    }
    grant_after_improvement_printed_cost_gain(p, card_defs, &item.cost())?;
    grant_animals_after_major_improvement(p, card_defs)?;
    schedule_after_major_improvement(p, card_defs, round);
    Ok(())
}

pub(crate) fn animal_plan_with_cooked_overflow(
    player: &Player,
    animal: Animal,
    amount: u32,
) -> AnimalPlan {
    let mut plan = crate::card_events::auto_animal_plan(player, animal, amount);
    // Preserve housed animals; cook only overflow that would be discarded.
    if plan.discard > 0 && cook_value(player, animal).is_some() {
        plan.cook = std::mem::take(&mut plan.discard);
    }
    plan
}

/// Schedule deliveries for each major improvement actually built, including
/// exchanges and builds outside the worker action's post-work scan.
pub(crate) fn schedule_after_major_improvement(
    player: &mut Player,
    definitions: &[crate::cards::CardDefinition],
    round: u8,
) {
    for id in player.played_cards.clone() {
        let Some(card) = definitions.iter().find(|card| card.id == id) else {
            continue;
        };
        for effect in &card.effects {
            if let crate::cards::CardEffect::AfterMajorImprovementPlaceOnRoundSpaces {
                good,
                amount,
                rounds,
            } = *effect
            {
                for offset in 1..=rounds {
                    player.schedule_round_space_delivery(
                        round.saturating_add(offset),
                        &id,
                        crate::model::RoundSpacePayload::Good { good, amount },
                    );
                }
            }
        }
    }
}

/// D080 レンガハンマー (Brick Hammer): after the owner resolves an improvement
/// whose PRINTED cost contains at least `cost_min_amount` of `cost_good`, grant
/// `amount` of `good` (printed: printed clay >= 2 -> 1 stone).
///
/// `printed_cost` is the built improvement's printed cost —
/// `Improvement::cost()` for a major, `cards::printed_minor_improvement_cost`
/// for a minor. Discounts, substitutions and the goods actually handed over
/// never change the judgment, and only the OWNER's cards are scanned. Called
/// from the `buy_improvement` funnel (every paid major build) and from the
/// granted/free major builds that bypass it, so a build is counted exactly
/// once per improvement added to a player.
pub(crate) fn grant_after_improvement_printed_cost_gain(
    player: &mut Player,
    definitions: &[crate::cards::CardDefinition],
    printed_cost: &[(Good, u32)],
) -> Result<()> {
    for id in player.played_cards.clone() {
        let Some(card) = definitions.iter().find(|card| card.id == id) else {
            continue;
        };
        for effect in &card.effects {
            let crate::cards::CardEffect::AfterImprovementGainIfPrintedCost {
                good,
                amount,
                cost_good,
                cost_min_amount,
            } = *effect
            else {
                continue;
            };
            let mut printed = 0;
            for (printed_good, printed_amount) in printed_cost {
                if *printed_good == cost_good {
                    printed = printed.max(*printed_amount);
                }
            }
            if printed < cost_min_amount {
                continue;
            }
            let next = player
                .supply
                .get(good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            player.supply.set(good, next);
        }
    }
    Ok(())
}

pub(crate) fn grant_animals_after_major_improvement(
    player: &mut Player,
    definitions: &[crate::cards::CardDefinition],
) -> Result<()> {
    for id in player.played_cards.clone() {
        let Some(card) = definitions.iter().find(|card| card.id == id) else {
            continue;
        };
        for effect in &card.effects {
            let crate::cards::CardEffect::AfterImprovementGainAnimalIfMajor { animal, amount } =
                *effect
            else {
                continue;
            };
            let before = player.animal_count(animal);
            let plan = animal_plan_with_cooked_overflow(player, animal, amount);
            place_animals(player, &plan, amount, definitions)?;
            if player.animal_count(animal) > before {
                crate::card_events::award_animal_acquisition_bonuses_with_definitions(
                    definitions,
                    player,
                )?;
            }
        }
    }
    Ok(())
}
