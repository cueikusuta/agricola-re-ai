//! Card playability checks, cost resolution/payment, prerequisites, and `play*` helpers.
//! Split from `src/cards/mod.rs` (Issue #2113) with no behavior changes.

use super::*;

/// Card upgrades live in the played area, outside the ten market pieces.
pub(crate) fn has_any_improvement(player: &Player, options: &[Improvement]) -> bool {
    let upgraded = options.contains(&Improvement::LargePottery)
        && player.played_cards.iter().any(|id| id == "D060");
    upgraded || options.iter().any(|imp| player.improvements.contains(imp))
}

/// Verify card affordability using aggregate costs (including occupation fees).
pub(crate) fn card_costs(
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    round: Option<u8>,
) -> Option<std::collections::BTreeMap<Good, u32>> {
    // Discounts apply to the total, which can exceed u32 before discounting.
    let mut amounts = std::collections::BTreeMap::<Good, u64>::new();
    for &(good, amount) in &card.cost {
        let total = amounts.entry(good).or_default();
        *total = total.checked_add(u64::from(amount))?;
    }
    for effect in &card.effects {
        let (goods, multiplier) = match effect {
            CardEffect::AdditionalPlayCostInRounds { rounds, goods } if rounds.matches(round?) => {
                (goods, 1)
            }
            CardEffect::PlayCostPerFamilyMember { goods } => (goods, u64::from(player.family)),
            _ => continue,
        };
        for &(good, amount) in goods {
            let total = amounts.entry(good).or_default();
            *total = total.checked_add(u64::from(amount).checked_mul(multiplier)?)?;
        }
    }
    if card.kind == CardKind::MinorImprovement {
        let clay_discount = if player.played_cards.iter().any(|id| id == "C122") {
            1
        } else {
            0
        };
        for (good, discount) in [
            (Good::Wood, player.improvement_wood_discount),
            (Good::Clay, clay_discount),
            (Good::Stone, player.stone_cost_discount),
        ] {
            if let Some(total) = amounts.get_mut(&good) {
                *total = total.saturating_sub(u64::from(discount));
            }
        }
    }
    let food = amounts.entry(Good::Food).or_default();
    *food = food.checked_add(u64::from(extra_food))?;
    amounts
        .into_iter()
        .map(|(good, total)| Some((good, u32::try_from(total).ok()?)))
        .collect()
}

pub(crate) fn payable_costs_with_plan(
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    round: Option<u8>,
    plan: Option<&crate::model::CostSubstitutionPlan>,
) -> Result<std::collections::BTreeMap<Good, u32>, String> {
    let scope = match card.kind {
        // D025 (MultiType) is played via the minor-improvement channel, so its
        // (empty) cost substitutes as an improvement cost.
        CardKind::MinorImprovement | CardKind::MultiType => {
            crate::model::CostSubstitutionScope::ImprovementCost
        }
        CardKind::Occupation => crate::model::CostSubstitutionScope::OccupationCost,
    };
    let costs = card_costs(card, player, extra_food, round)
        .ok_or_else(|| "cannot pay card costs".to_string())?;
    player.resolve_cost_with_substitution_plan(scope, &costs, plan)
}

pub(crate) fn payable_costs(
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    round: Option<u8>,
) -> Option<std::collections::BTreeMap<Good, u32>> {
    payable_costs_with_plan(card, player, extra_food, round, None).ok()
}

/// Raw affordability without a card set. Use `can_play` for an actual play,
/// including effects from cards already in front of the owner.
pub fn affordable(card: &CardDefinition, player: &Player, extra_food: u32) -> bool {
    payable_costs(card, player, extra_food, None).is_some()
}

/// Project an improvement's mandatory pre-payment income once. Used for
/// affordability, price choices and committing either kind of improvement.
pub(crate) fn payer_before_improvement_cost<'a>(
    definitions: &[CardDefinition],
    player: &'a Player,
) -> Result<std::borrow::Cow<'a, Player>, String> {
    use std::borrow::Cow;
    let mut payer = Cow::Borrowed(player);
    for id in &player.played_cards {
        let Some(card) = definitions.iter().find(|card| card.id == *id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::Passive {
                rule: PassiveRule::BeforeImprovementCostGain { good, amount },
            } = effect
            {
                safe_gain(payer.to_mut(), *good, *amount)?;
            }
        }
    }
    Ok(payer)
}

/// Expand a [`PlayCostExpr`] into its flat list of concrete cost options for
/// `round`. Returns an empty `Vec` if a `ByRound` expression has no band
/// covering `round` (fail-closed, e.g. A020 after round 5).
pub fn expand_play_cost_expr(expr: &PlayCostExpr, round: u8) -> Vec<ResolvedPlayCostOption> {
    match expr {
        PlayCostExpr::Item { item } => {
            let mut opt = ResolvedPlayCostOption::default();
            match *item {
                PlayCostAtom::Good { good, amount } => {
                    if amount > 0 {
                        opt.goods.insert(good, amount);
                    }
                }
                PlayCostAtom::Animal { animal, amount } => {
                    if amount > 0 {
                        opt.animals.insert(animal, amount);
                    }
                }
                PlayCostAtom::ReturnStable { amount } => {
                    opt.return_stables = amount;
                }
                PlayCostAtom::ReturnSupplyStable { amount } => {
                    opt.return_supply_stables = amount;
                }
            }
            vec![opt]
        }
        PlayCostExpr::AllOf { items } => {
            let mut acc = vec![ResolvedPlayCostOption::default()];
            for sub in items {
                let sub_opts = expand_play_cost_expr(sub, round);
                if sub_opts.is_empty() {
                    return Vec::new();
                }
                let mut next = Vec::with_capacity(acc.len().saturating_mul(sub_opts.len()));
                for base in &acc {
                    for add in &sub_opts {
                        if let Some(merged) = merge_cost_options(base, add) {
                            next.push(merged);
                        }
                    }
                }
                acc = next;
            }
            acc
        }
        PlayCostExpr::OneOf { options } => {
            let mut out = Vec::new();
            for sub in options {
                out.extend(expand_play_cost_expr(sub, round));
            }
            out
        }
        PlayCostExpr::ByRound { bands } => {
            let Some(band) = bands
                .iter()
                .find(|b| round >= b.min_round && round <= b.max_round)
            else {
                return Vec::new();
            };
            expand_play_cost_expr(&band.cost, round)
        }
    }
}

pub(crate) enum BeforeCardCostError {
    OccupationForbidden,
    GainOverflow,
}

impl From<BeforeCardCostError> for String {
    fn from(error: BeforeCardCostError) -> Self {
        match error {
            BeforeCardCostError::OccupationForbidden => "cannot play another occupation".into(),
            BeforeCardCostError::GainOverflow => "card resource overflow".into(),
        }
    }
}

fn merge_cost_options(
    a: &ResolvedPlayCostOption,
    b: &ResolvedPlayCostOption,
) -> Option<ResolvedPlayCostOption> {
    let mut out = a.clone();
    for (&good, &amount) in &b.goods {
        let entry = out.goods.entry(good).or_insert(0);
        *entry = entry.checked_add(amount)?;
    }
    for (&animal, &amount) in &b.animals {
        let entry = out.animals.entry(animal).or_insert(0);
        *entry = entry.checked_add(amount)?;
    }
    out.return_stables = out.return_stables.checked_add(b.return_stables)?;
    out.return_supply_stables = out
        .return_supply_stables
        .checked_add(b.return_supply_stables)?;
    Some(out)
}

/// Returns whether `card` declares at least one `CardEffect::PlayCost`.
pub fn has_play_cost_expr(card: &CardDefinition) -> bool {
    card.effects
        .iter()
        .any(|e| matches!(e, CardEffect::PlayCost { .. }))
}

/// Expand all declared play-cost options for `card` in `round` (before
/// affordability filtering so option indices stay stable).
pub fn raw_card_cost_options(card: &CardDefinition, round: u8) -> Vec<ResolvedPlayCostOption> {
    let mut base = ResolvedPlayCostOption::default();
    for &(good, amount) in &card.cost {
        if amount > 0 {
            let Some(next) = base
                .goods
                .get(&good)
                .copied()
                .unwrap_or(0)
                .checked_add(amount)
            else {
                return Vec::new();
            };
            base.goods.insert(good, next);
        }
    }
    let mut acc = vec![base];
    for effect in &card.effects {
        if let CardEffect::PlayCost { expr } = effect {
            let sub_opts = expand_play_cost_expr(expr, round);
            if sub_opts.is_empty() {
                return Vec::new();
            }
            let mut next = Vec::with_capacity(acc.len().saturating_mul(sub_opts.len()));
            for b in &acc {
                for add in &sub_opts {
                    if let Some(merged) = merge_cost_options(b, add) {
                        next.push(merged);
                    }
                }
            }
            acc = next;
        }
    }
    acc
}

/// Printed cost of a minor improvement in `round`, as `(good, amount)` pairs.
///
/// This is what the card is DEFINED with, not what the owner pays: the printed
/// `cost` field, plus — for cards whose printed cost is a choice
/// (`CardEffect::PlayCost`, e.g. A064's 「木材1とレンガ4、または石材2」) — the
/// most expensive branch per good. Choice-cost cards carry no separate base
/// cost (their `cost` is empty), so the per-good maximum over the branches is
/// maximum quantity per good across branches, including the fixed base.
/// Legacy alternatives (A064) are paid separately from raw cost options.
pub fn printed_minor_improvement_cost(card: &CardDefinition, round: u8) -> Vec<(Good, u32)> {
    let mut printed = std::collections::BTreeMap::<Good, u32>::new();
    let mut options = raw_card_cost_options(card, round);
    if options.is_empty() {
        // Overflowed/collapsed expansion: fall back to the printed base cost.
        options.push(ResolvedPlayCostOption {
            goods: card.cost.iter().copied().collect(),
            ..ResolvedPlayCostOption::default()
        });
    }
    for option in options {
        for (good, amount) in option.goods {
            let entry = printed.entry(good).or_insert(0);
            *entry = (*entry).max(amount);
        }
    }
    for effect in &card.effects {
        if let CardEffect::OnPlayPayAlternativeCost { options } = effect {
            let mut maxima = std::collections::BTreeMap::<Good, u32>::new();
            for option in options {
                let mut totals = std::collections::BTreeMap::<Good, u32>::new();
                for &(good, amount) in option {
                    let total = totals.entry(good).or_default();
                    *total = total.saturating_add(amount);
                }
                for (good, total) in totals {
                    let max = maxima.entry(good).or_default();
                    *max = (*max).max(total);
                }
            }
            for (good, amount) in maxima {
                let total = printed.entry(good).or_default();
                *total = total.saturating_add(amount);
            }
        }
    }
    printed.into_iter().collect()
}

/// Indices of farm cells holding a stable that can be returned to supply
/// without orphaning any animals. Prefers empty unfenced stables first, then
/// stables in pastures whose animals still fit after removing one stable.
fn removable_stable_cells(player: &Player) -> Vec<usize> {
    let mut unfenced = Vec::new();
    let mut fenced = Vec::new();
    for (idx, cell) in player.farm.iter().enumerate() {
        if !cell.stable {
            continue;
        }
        match cell.tile {
            Tile::Pasture { id } => {
                if let Some(pasture) = player.pastures.iter().find(|p| p.id == id) {
                    if pasture.quantity == 0 {
                        fenced.push(idx);
                    } else {
                        let stables_in_pasture = pasture
                            .cells
                            .iter()
                            .filter(|&&c| player.farm[c].stable)
                            .count() as u32;
                        let cap_after = if stables_in_pasture > 1 {
                            (pasture.cells.len() as u32)
                                .saturating_mul(2)
                                .saturating_mul(1u32 << (stables_in_pasture - 1).min(4))
                        } else {
                            (pasture.cells.len() as u32).saturating_mul(2)
                        };
                        if pasture.quantity <= cap_after {
                            fenced.push(idx);
                        }
                    }
                }
            }
            _ => {
                if cell.stable_animal.is_none() {
                    unfenced.push(idx);
                }
            }
        }
    }
    unfenced.extend(fenced);
    unfenced
}

fn resolve_single_option_for_player(
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    raw: &ResolvedPlayCostOption,
) -> Option<ResolvedPlayCostOption> {
    let mut goods = std::collections::BTreeMap::<Good, u64>::new();
    for (&good, &amount) in &raw.goods {
        let total = goods.entry(good).or_default();
        *total = total.checked_add(u64::from(amount))?;
    }
    if card.kind == CardKind::MinorImprovement {
        for (good, discount) in [
            (Good::Wood, player.improvement_wood_discount),
            (Good::Stone, player.stone_cost_discount),
        ] {
            if let Some(total) = goods.get_mut(&good) {
                *total = total.saturating_sub(u64::from(discount));
            }
        }
    }
    if extra_food > 0 {
        let food = goods.entry(Good::Food).or_default();
        *food = food.checked_add(u64::from(extra_food))?;
    }
    let goods_u32: std::collections::BTreeMap<Good, u32> = goods
        .into_iter()
        .filter(|&(_, total)| total > 0)
        .map(|(good, total)| Some((good, u32::try_from(total).ok()?)))
        .collect::<Option<_>>()?;
    let scope = match card.kind {
        // Same channel rule as payable_costs_with_plan: MultiType (D025) rides
        // the minor-improvement channel.
        CardKind::MinorImprovement | CardKind::MultiType => {
            crate::model::CostSubstitutionScope::ImprovementCost
        }
        CardKind::Occupation => crate::model::CostSubstitutionScope::OccupationCost,
    };
    let resolved_goods = player.resolve_cost_with_substitutions(scope, &goods_u32)?;
    for (&animal, &amount) in &raw.animals {
        if player.animal_count(animal) < amount {
            return None;
        }
    }
    if raw.return_stables > 0 && removable_stable_cells(player).len() < raw.return_stables as usize
    {
        return None;
    }
    if raw.return_supply_stables > 0
        && player.stables_remaining_in_stock() < raw.return_supply_stables as usize
    {
        return None;
    }
    Some(ResolvedPlayCostOption {
        goods: resolved_goods,
        animals: raw.animals.clone(),
        return_stables: raw.return_stables,
        return_supply_stables: raw.return_supply_stables,
    })
}

/// Round-aware affordability check supporting both legacy `card.cost` and
/// `CardEffect::PlayCost` (`V08_PLAY_COST`).
pub fn affordable_in_round(
    card: &CardDefinition,
    player: &Player,
    round: u8,
    extra_food: u32,
) -> bool {
    if !has_play_cost_expr(card) {
        return affordable(card, player, extra_food);
    }
    raw_card_cost_options(card, round)
        .iter()
        .any(|opt| resolve_single_option_for_player(card, player, extra_food, opt).is_some())
}

fn pay_animals_from_farm(player: &mut Player, kind: Animal, count: u32) -> Result<(), String> {
    if count == 0 {
        return Ok(());
    }
    if player.animal_count(kind) < count {
        return Err(format!("not enough {kind:?} to pay card cost"));
    }
    let mut remaining = count;
    if player.pet == Some(kind) && remaining > 0 {
        player.pet = None;
        remaining -= 1;
    }
    if remaining > 0 {
        for cell in &mut player.farm {
            if cell.stable_animal == Some(kind) && remaining > 0 {
                let take_extra = remaining.min(cell.stable_extra);
                cell.stable_extra -= take_extra;
                remaining -= take_extra;
                if remaining > 0 {
                    cell.stable_animal = None;
                    remaining -= 1;
                }
            }
        }
    }
    if remaining > 0 {
        for pasture in &mut player.pastures {
            if pasture.animal == Some(kind) && remaining > 0 {
                let take = remaining.min(pasture.quantity);
                pasture.quantity -= take;
                remaining -= take;
                if pasture.quantity == 0 {
                    pasture.animal = None;
                }
            }
        }
    }
    if remaining > 0 {
        for holding in &mut player.card_animal_holdings {
            while remaining > 0 {
                if let Some(pos) = holding.animals.iter().position(|&a| a == kind) {
                    holding.animals.remove(pos);
                    remaining -= 1;
                } else {
                    break;
                }
            }
        }
    }
    if remaining > 0 {
        return Err(format!("failed to remove {kind:?} for card cost"));
    }
    Ok(())
}

fn return_stables_from_farm(player: &mut Player, count: u32) -> Result<(), String> {
    if count == 0 {
        return Ok(());
    }
    let cells = removable_stable_cells(player);
    if cells.len() < count as usize {
        return Err("cannot return required stable without orphaning animals".into());
    }
    for idx in cells.into_iter().take(count as usize) {
        player.farm[idx].stable = false;
    }
    Ok(())
}

fn pay_resolved_cost_option(
    player: &mut Player,
    opt: &ResolvedPlayCostOption,
) -> Result<(), String> {
    for (&good, &amount) in &opt.goods {
        player.supply.pay(good, amount)?;
    }
    for (&animal, &amount) in &opt.animals {
        pay_animals_from_farm(player, animal, amount)?;
    }
    return_stables_from_farm(player, opt.return_stables)?;
    if opt.return_supply_stables > 0 {
        player.remove_stables_from_stock(opt.return_supply_stables as usize)?;
    }
    Ok(())
}

/// Check ongoing play restrictions and project mandatory income without changing
/// the game. Moonshine (B003) shares this step but retains its own replacement fee.
pub(crate) fn payer_before_card_cost<'a>(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &'a Player,
    card_counters: Option<&BTreeMap<String, BTreeMap<Good, u32>>>,
) -> Result<std::borrow::Cow<'a, Player>, BeforeCardCostError> {
    use std::borrow::Cow;
    if card.kind != CardKind::Occupation {
        return Ok(Cow::Borrowed(player));
    }
    let mut food = Some(player.supply.food);
    for id in &player.played_cards {
        let Some(source) = definitions.iter().find(|def| &def.id == id) else {
            continue;
        };
        for effect in &source.effects {
            match effect {
                CardEffect::Passive {
                    rule: PassiveRule::ForbidOccupationPlay,
                } => {
                    return Err(BeforeCardCostError::OccupationForbidden);
                }
                CardEffect::Passive {
                    rule: PassiveRule::BeforeOccupationCost(rule),
                } if rule.source_card == source.id => {
                    let credit = crate::field_sow_occ_ops::total_before_pay_occupation_food(
                        std::slice::from_ref(rule),
                        &card.id,
                    );
                    food = food.and_then(|total| total.checked_add(credit));
                }
                CardEffect::Passive {
                    rule: PassiveRule::BeforeOccupationCostCopyFoodCounter,
                } => {
                    let credit = card_counters
                        .and_then(|cards| cards.get(&source.id))
                        .and_then(|goods| goods.get(&Good::Food))
                        .copied()
                        .unwrap_or_default();
                    food = food.and_then(|total| total.checked_add(credit));
                }
                _ => {}
            }
        }
    }
    let food = food.ok_or(BeforeCardCostError::GainOverflow)?;
    if food == player.supply.food {
        return Ok(Cow::Borrowed(player));
    }
    let mut payer = player.clone();
    payer.supply.food = food;
    Ok(Cow::Owned(payer))
}

/// The payer a card's payment starts from: mandatory pre-cost income credited
/// (improvement-channel gains such as B075 木工作業場, occupation food credits).
/// MultiType (D025) rides the minor-improvement channel, so it projects from
/// the improvement payer like minors do.
fn pre_cost_income_payer<'a>(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &'a Player,
    context: CardPlayContext<'_>,
) -> Result<std::borrow::Cow<'a, Player>, String> {
    Ok(match card.kind {
        CardKind::MinorImprovement | CardKind::MultiType => {
            payer_before_improvement_cost(definitions, player)?
        }
        CardKind::Occupation => {
            payer_before_card_cost(definitions, card, player, context.card_counters)?
        }
    })
}

/// Legality, policy detail selection and commit use the same post-payment supply.
/// The full fee still reaches the cost resolver and after-play effects.
pub(crate) fn projected_card_supply(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    context: CardPlayContext<'_>,
    plan: Option<&crate::model::CostSubstitutionPlan>,
) -> Result<crate::model::Supply, String> {
    projected_card_payment(definitions, card, player, extra_food, context, plan).map(|p| p.0)
}

fn projected_card_payment(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    context: CardPlayContext<'_>,
    plan: Option<&crate::model::CostSubstitutionPlan>,
) -> Result<(crate::model::Supply, u32), String> {
    let payer = pre_cost_income_payer(definitions, card, player, context)?;
    if card.id == "D082" {
        let animal_cost = crate::field_sow_occ_ops::AnimalPlayCost::d082_hunting_trophy();
        let can_cook = crate::field_sow_occ_ops::can_pay_animal_play_cost(
            &payer,
            &animal_cost,
            crate::field_sow_occ_ops::AnimalPaymentMode::Cook,
        );
        let can_return = crate::field_sow_occ_ops::can_pay_animal_play_cost(
            &payer,
            &animal_cost,
            crate::field_sow_occ_ops::AnimalPaymentMode::ReturnToSupply,
        );
        if !can_cook && !can_return {
            return Err("cannot pay animal play cost".into());
        }
    }
    let mut supply = payer.supply.clone();
    for (good, amount) in
        payable_costs_with_plan(card, &payer, extra_food, Some(context.round()), plan)?
    {
        supply.pay(good, amount)?;
    }
    for effect in &card.effects {
        if let CardEffect::OnPlayPayAlternativeCost { options } = effect {
            let can_pay_any = options.iter().any(|opt| {
                opt.iter()
                    .all(|(good, amount)| supply.get(*good) >= *amount)
            });
            if !can_pay_any {
                return Err("cannot pay alternative card cost".into());
            }
        }
    }
    if !crate::on_play_immediate_batch_ops::mandatory_on_play_executable(
        card,
        payer.family,
        supply.food,
        context.round(),
    ) {
        return Err(crate::on_play_immediate_batch_ops::C127_NOT_EXECUTABLE.into());
    }
    // C165 獲物捕り: the mandatory on-play payment of 1 food per remaining
    // harvest comes on top of the normal occupation cost (Compendium v4.1,
    // BGA bug #200695). Gate play legality and payment here so the card cannot
    // be played for free when the owner lacks the food.
    if card.id == "C165" {
        let required = crate::on_play_immediate_batch_ops::remaining_harvests(context.round());
        if supply.get(Good::Food) < required {
            return Err("cannot pay C165 remaining-harvest food".into());
        }
    }
    let paid_wood = payer.supply.wood.saturating_sub(supply.wood);
    Ok((supply, paid_wood))
}

pub(crate) fn remove_animals_any(
    player: &mut Player,
    kind: Animal,
    count: u32,
) -> Result<(), String> {
    pay_animals_from_farm(player, kind, count)
}

pub(crate) fn auto_place_animals_with_capacity(
    player: &mut Player,
    kind: Animal,
    count: u32,
    definitions: &[CardDefinition],
) -> Result<(), String> {
    let plan = crate::card_events::auto_animal_plan(player, kind, count);
    if plan.discard > 0 {
        return Err(format!("no capacity for {kind:?}"));
    }
    crate::engine::place_animals(player, &plan, count, definitions)
}

pub(crate) fn sow_first_empty_field(
    player: &mut Player,
    crop: crate::model::Crop,
    max_fields: u8,
) -> Result<(), String> {
    let crop_good = match crop {
        crate::model::Crop::Grain => Good::Grain,
        crate::model::Crop::Vegetable => Good::Vegetable,
    };
    let mut planted = 0u8;
    for (cell_index, cell) in player.farm.iter_mut().enumerate() {
        if planted >= max_fields {
            break;
        }
        if matches!(cell.tile, Tile::Field { crop: None, .. }) && cell.field_stones == 0 {
            // B068 マメ畑: the vegetable-only field accepts only vegetables, so
            // an automatic grain sow must skip it — the same guard the chosen
            // target path enforces (engine::sow, farm_geometry
            // sow_into_specific_field). A direct write here would bypass that
            // choke point and leave grain on a vegetable-only field, which
            // validate_state rejects ("grain on a vegetable-only field").
            if crop == crate::model::Crop::Grain
                && player.vegetable_only_fields.contains(&cell_index)
            {
                continue;
            }
            player.supply.pay(crop_good, 1)?;
            let tokens = match crop {
                crate::model::Crop::Grain => 3,
                crate::model::Crop::Vegetable => 2,
            };
            cell.tile = Tile::Field {
                crop: Some(crop),
                remaining: tokens,
            };
            planted += 1;
        }
    }
    if planted == 0 {
        return Err("no empty field available to sow".into());
    }
    Ok(())
}

pub(crate) fn has_minor_choice(card: &CardDefinition) -> bool {
    card.effects.iter().any(|e| {
        matches!(
            e,
            CardEffect::OnPlayPayAlternativeCost { .. }
                | CardEffect::OnPlayBuyAnimalWithFood { .. }
                | CardEffect::OnPlayExchangeUpTo { .. }
                | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
                | CardEffect::OnPlayReturnStablesForGood { .. }
                | CardEffect::OnPlayPlaceAlternatingPayloads { .. }
        )
    })
}

fn barter_animal_and_cost(idx: usize) -> Option<(Animal, u32)> {
    match idx {
        0 => Some((Animal::Sheep, 2)),
        1 => Some((Animal::Boar, 3)),
        2 => Some((Animal::Cattle, 4)),
        _ => None,
    }
}

fn decode_barter_option(option: usize, max_exchanges: u8) -> Option<Vec<(Animal, u32)>> {
    if option == 0 {
        return Some(vec![]);
    }
    if option <= 3 && max_exchanges >= 1 {
        return barter_animal_and_cost(option - 1).map(|x| vec![x]);
    }
    if max_exchanges >= 2 && (4..=12).contains(&option) {
        let first = barter_animal_and_cost((option - 4) / 3)?;
        let second = barter_animal_and_cost((option - 4) % 3)?;
        return Some(vec![first, second]);
    }
    None
}

pub(super) fn pay_building_resources(
    supply: &mut crate::model::Supply,
    mut total: u32,
) -> Result<(), String> {
    let available: u32 = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
        .iter()
        .map(|g| supply.get(*g))
        .sum();
    if available < total {
        return Err("not enough building resources".into());
    }
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        if total == 0 {
            break;
        }
        let take = supply.get(good).min(total);
        if take > 0 {
            supply.pay(good, take)?;
            total -= take;
        }
    }
    Ok(())
}

pub(crate) fn validate_minor_choice(
    card: &CardDefinition,
    player: &Player,
    option: usize,
) -> Result<(), String> {
    for effect in &card.effects {
        match effect {
            CardEffect::OnPlayPayAlternativeCost { options } => {
                let opt = options
                    .get(option)
                    .ok_or_else(|| "on-play choice index out of range".to_string())?;
                if !opt
                    .iter()
                    .all(|(good, amount)| player.supply.get(*good) >= *amount)
                {
                    return Err("cannot pay chosen alternative cost".into());
                }
                return Ok(());
            }
            CardEffect::OnPlayBuyAnimalWithFood { options } => {
                if option > options.len() {
                    return Err("on-play choice index out of range".into());
                }
                if option > 0 {
                    let (animal, food_cost) = options[option - 1];
                    if player.supply.food < food_cost {
                        return Err("not enough food to buy animal".into());
                    }
                    let plan = crate::card_events::auto_animal_plan(player, animal, 1);
                    if plan.discard > 0 {
                        return Err("no capacity for chosen animal".into());
                    }
                }
                return Ok(());
            }
            CardEffect::OnPlayExchangeUpTo {
                give, max_amount, ..
            } => {
                if option > *max_amount as usize {
                    return Err("on-play choice index out of range".into());
                }
                if player.supply.get(*give) < option as u32 {
                    return Err("not enough resources to exchange".into());
                }
                return Ok(());
            }
            CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                let trades = decode_barter_option(option, *max_exchanges)
                    .ok_or_else(|| "on-play choice index out of range".to_string())?;
                let total_cost: u32 = trades.iter().map(|(_, c)| *c).sum();
                let available: u32 = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                    .iter()
                    .map(|g| player.supply.get(*g))
                    .sum();
                if available < total_cost {
                    return Err("not enough building resources for barter".into());
                }
                return Ok(());
            }
            CardEffect::OnPlayReturnStablesForGood { max_stables, .. } => {
                if option > *max_stables as usize {
                    return Err("on-play choice index out of range".into());
                }
                if option > player.occupied_stables() {
                    return Err("not enough stables on farm to return".into());
                }
                return Ok(());
            }
            CardEffect::OnPlayPlaceAlternatingPayloads { .. } => {
                if option >= 2 {
                    return Err("on-play choice index out of range".into());
                }
                return Ok(());
            }
            _ => {}
        }
    }
    Err("card does not offer an on-play choice".into())
}

/// Validate an on-play choice where `apply_minor_choice` will pay it: against
/// the supply with mandatory pre-cost income credited and the printed base
/// cost paid. The same projection backs legality (`can_play_in_context`) and
/// the detail policies' option selection, so engine-side validation can never
/// be stricter than the payment it guards — B075 木工作業場 credits 1 wood
/// before improvement costs, and that wood funds B043 料理店's 2-wood branch.
/// Chosen-option diagnostics (`cannot pay chosen alternative cost`) stay, even
/// when no option is payable at all.
pub(crate) fn validate_minor_choice_in_context(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &Player,
    context: CardPlayContext<'_>,
    plan: Option<&crate::model::CostSubstitutionPlan>,
    option: usize,
) -> Result<(), String> {
    if !has_minor_choice(card) {
        return Err("card does not offer an on-play choice".into());
    }
    let mut projected = pre_cost_income_payer(definitions, card, player, context)?.into_owned();
    for (good, amount) in payable_costs_with_plan(card, &projected, 0, Some(context.round()), plan)?
    {
        projected.supply.pay(good, amount)?;
    }
    validate_minor_choice(card, &projected, option)
}

pub(crate) fn apply_minor_choice(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &mut Player,
    option: usize,
) -> Result<(), String> {
    for effect in &card.effects {
        match effect {
            CardEffect::OnPlayPayAlternativeCost { options } => {
                let opt = options
                    .get(option)
                    .ok_or_else(|| "on-play choice index out of range".to_string())?;
                for (good, amount) in opt {
                    player.supply.pay(*good, *amount)?;
                }
                return Ok(());
            }
            CardEffect::OnPlayBuyAnimalWithFood { options } => {
                if option > 0 {
                    let (animal, food_cost) = options[option - 1];
                    player.supply.pay(Good::Food, food_cost)?;
                    auto_place_animals_with_capacity(player, animal, 1, definitions)?;
                }
                return Ok(());
            }
            CardEffect::OnPlayExchangeUpTo {
                give,
                receive,
                max_amount,
            } => {
                let n = (option as u32).min(*max_amount);
                player.supply.pay(*give, n)?;
                safe_gain(player, *receive, n)?;
                return Ok(());
            }
            CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                let trades = decode_barter_option(option, *max_exchanges)
                    .ok_or_else(|| "on-play choice index out of range".to_string())?;
                for (animal, cost) in trades {
                    pay_building_resources(&mut player.supply, cost)?;
                    auto_place_animals_with_capacity(player, animal, 1, definitions)?;
                }
                return Ok(());
            }
            CardEffect::OnPlayReturnStablesForGood {
                max_stables,
                good,
                amount_per_stable,
            } => {
                crate::cards::apply_return_stables_for_good(
                    player,
                    *max_stables,
                    *good,
                    *amount_per_stable,
                    option,
                )?;
                return Ok(());
            }
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn occupation_count(set: &CardSet, player: &Player) -> usize {
    player
        .played_cards
        .iter()
        .filter(|id| {
            set.definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .count()
}

/// Cards in front of `player`: occupations plus purchased major improvements
/// plus played minor-improvement cards. This is the counting rule
/// [`CardRequirement::MinimumCardsInFront`] records (E041 泥水 5枚,
/// D047 教会墓地 10枚) and the rule C032 張出便所 prints as 「自分の前に出して
/// いるカード」. `MultiType` cards count in neither half. Reads a raw
/// definition list so the observation/policy projections, which carry
/// `card_definitions` rather than a `CardSet`, need no clone.
pub fn cards_in_front(definitions: &[CardDefinition], player: &Player) -> u32 {
    let count_kind = |kind: CardKind| {
        player
            .played_cards
            .iter()
            .filter(|id| {
                definitions
                    .iter()
                    .any(|card| card.id == **id && card.kind == kind)
            })
            .count() as u32
    };
    let minors = count_kind(CardKind::MinorImprovement);
    count_kind(CardKind::Occupation) + minors + player.improvements.len() as u32
}

/// The largest [`cards_in_front`] count across every seat, the owner included.
/// C032 張出便所 is unplayable while ANY seat reaches 5, i.e. while this
/// maximum exceeds 4.
pub fn max_cards_in_front_any_player(definitions: &[CardDefinition], players: &[Player]) -> u32 {
    players
        .iter()
        .map(|player| cards_in_front(definitions, player))
        .max()
        .unwrap_or(0)
}

/// Count completed harvests strictly before `round`.
/// Uses `HARVEST_ROUNDS` from the model, so round 8 has harvests 4 and 7
/// completed (count 2), round 11 has 4, 7, 9 (count 3), etc.
pub(crate) fn completed_harvest_count(round: u8) -> u32 {
    crate::model::HARVEST_ROUNDS
        .iter()
        .filter(|&&harvest_round| harvest_round < round)
        .count() as u32
}

/// Count clay rooms (rooms in a clay house). Stone rooms (石造り部屋) are not
/// clay rooms and are not counted, matching the printed card / BGA text
/// "1 clay per clay room (レンガの部屋)" for C005 改修 (Remodeling): a stone
/// house has stone rooms, not clay rooms.
pub(crate) fn clay_room_count(player: &Player) -> usize {
    if player.house == House::Clay {
        player.rooms()
    } else {
        0
    }
}

/// Count major improvements in the bottom row of the major-improvement supply board.
///
/// The five printed slots are shared with
/// `MajorViaMinorScope::SupplyBoardBottomRow` (Lookout Revised Edition rules, p. 2).
pub(crate) fn major_improvements_bottom_row(player: &Player) -> usize {
    player
        .improvements
        .iter()
        .filter(|imp| SUPPLY_BOARD_BOTTOM_ROW_MAJORS.contains(imp))
        .count()
}

/// Count sown fields: fields with a crop planted, plus fields carrying C006
/// stones (`field_stones > 0`) that count as cultivated until the field phase
/// reset harvests the stones.
pub(crate) fn sown_field_count(player: &Player) -> usize {
    player
        .farm
        .iter()
        .filter(|cell| {
            matches!(cell.tile, Tile::Field { crop: Some(_), .. }) || cell.field_stones > 0
        })
        .count()
        + player
            .card_fields
            .iter()
            .map(|cf| cf.sown_slots())
            .sum::<usize>()
}

/// Count farm fields and virtual field slots with at least one of this crop.
pub(crate) fn growing_crop_field_count(player: &Player, crop: Crop) -> u32 {
    let farm = player.farm.iter().filter(|cell| {
        matches!(cell.tile, Tile::Field { crop: Some(grown), remaining: 1.. } if grown == crop)
    }).count();
    let card = player
        .card_fields
        .iter()
        .flat_map(|field| field.slots.iter().flatten())
        .filter(|planting| planting.remaining > 0 && planting.crop.as_crop() == Some(crop))
        .count();
    (farm + card) as u32
}

/// B038 建設予定地 (Future Building Site): while the card is in play, an unused
/// farm space that touches a room cannot be used until every OTHER farm space
/// is used (a stable counts as used, matching the scoring `unused` category).
pub fn future_site_locked(p: &Player, i: usize) -> bool {
    if !p.future_building_site || i >= crate::model::FARM_CELLS {
        return false;
    }
    if !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return false;
    }
    let touches_room = crate::model::neighbors(i)
        .iter()
        .any(|&j| matches!(p.farm[j].tile, Tile::Room));
    if !touches_room {
        return false;
    }
    // Locked while any other farm space is still unused.
    p.farm
        .iter()
        .enumerate()
        .any(|(j, cell)| j != i && matches!(cell.tile, Tile::Empty) && !cell.stable)
}

pub(crate) fn unused_farm_spaces(p: &Player) -> usize {
    p.farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Empty) && !cell.stable)
        .count()
}

/// Farm-cell indices of the unused spaces the scoring `unused` category
/// penalises (`Tile::Empty`, no stable, not a B038 future-site exemption).
/// Single source of truth shared by the count below and D132's exemption
/// targets, so a space that carries no -1 penalty can never be paid for.
pub(crate) fn unused_scoring_space_indices(p: &Player) -> Vec<usize> {
    p.farm
        .iter()
        .enumerate()
        .filter(|(i, cell)| {
            matches!(cell.tile, Tile::Empty) && !cell.stable && !future_site_score_exempt(p, *i)
        })
        .map(|(i, _)| i)
        .collect()
}

pub(crate) fn unused_scoring_spaces(p: &Player) -> usize {
    unused_scoring_space_indices(p).len()
}

/// B038 scoring helper: an unused space adjacent to the house counts as used
/// (so it is not penalised in the scoring `unused` category) once every OTHER
/// farm space is used.
pub fn future_site_score_exempt(p: &Player, i: usize) -> bool {
    if !p.future_building_site || i >= crate::model::FARM_CELLS {
        return false;
    }
    if !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return false;
    }
    let touches_room = crate::model::neighbors(i)
        .iter()
        .any(|&j| matches!(p.farm[j].tile, Tile::Room));
    if !touches_room {
        return false;
    }
    // Exempt only when no OTHER farm space is unused.
    !p.farm
        .iter()
        .enumerate()
        .any(|(j, cell)| j != i && matches!(cell.tile, Tile::Empty) && !cell.stable)
}

/// Check if a player can play a card (costs and prerequisites).
/// Accommodate one gained animal on the farm: the granting card's own holding
/// space first (its slot accepts the species), then a pasture with room, then
/// an empty unfenced stable, then the pet slot. When nothing can take it the
/// animal is not gained. Deterministic order keeps replays and the content
/// hash stable; the player-facing order choice belongs to the placement
/// decision API, not to an on-play gain.
pub(super) fn accommodate_one_animal(
    player: &mut Player,
    card_id: &str,
    animal: Animal,
    set: &CardSet,
) {
    let definitions = &set.definitions;
    if crate::card_animal_hold::place(player, card_id, animal, definitions).is_ok() {
        return;
    }
    let pasture_id = player
        .pastures
        .iter()
        .find(|pasture| {
            (pasture.animal.is_none() || pasture.animal == Some(animal))
                && pasture.quantity < player.pasture_capacity(pasture)
        })
        .map(|pasture| pasture.id);
    if let Some(id) = pasture_id {
        let pasture = player
            .pastures
            .iter_mut()
            .find(|pasture| pasture.id == id)
            .expect("pasture found above");
        pasture.animal = Some(animal);
        pasture.quantity += 1;
        return;
    }
    let stable = (0..crate::model::FARM_CELLS).find(|&i| {
        player.farm[i].stable
            && matches!(player.farm[i].tile, Tile::Empty)
            && player.farm[i].stable_animal.is_none()
    });
    if let Some(index) = stable {
        player.farm[index].stable_animal = Some(animal);
        return;
    }
    if player.pet.is_none() {
        player.pet = Some(animal);
    }
}

/// Board information needed to evaluate a card play. Standalone card helpers
/// have no worker positions and cannot certify a board-dependent requirement.
#[derive(Clone, Copy)]
pub(crate) struct CardPlayContext<'a> {
    round: u8,
    worker_spaces: Option<&'a BTreeSet<Space>>,
    player_count: Option<usize>,
    card_counters: Option<&'a BTreeMap<String, BTreeMap<Good, u32>>>,
    /// C032 張出便所's whole-table window: the largest
    /// [`cards_in_front`] count over every seat. `None` on the boardless
    /// contexts, which carry no other seats' played areas, so
    /// [`CardRequirement::MaxCardsInPlayAnyPlayer`] fails closed there.
    max_cards_in_front: Option<u32>,
    /// C003 馬車旅行's prerequisite: the owner's remaining unplaced people
    /// after the current work placement (`work_quota - workers_placed - 1`).
    /// `None` on boardless contexts, so
    /// [`CardRequirement::HasUnplacedPerson`] fails closed there.
    unplaced_people: Option<u8>,
}

impl<'a> CardPlayContext<'a> {
    pub(super) fn without_board(round: u8) -> Self {
        Self::with_worker_spaces(round, None)
    }

    pub(crate) fn with_worker_spaces(
        round: u8,
        worker_spaces: Option<&'a BTreeSet<Space>>,
    ) -> Self {
        Self {
            round,
            worker_spaces,
            player_count: None,
            card_counters: None,
            max_cards_in_front: None,
            unplaced_people: None,
        }
    }

    pub(crate) fn for_seat(
        definitions: &[CardDefinition],
        public: &'a crate::model::PublicState,
        seat: usize,
    ) -> Self {
        let max_cards_in_front = max_cards_in_front_any_player(definitions, &public.players);
        let unplaced_people = public
            .work_quota
            .get(seat)
            .copied()
            .unwrap_or(0)
            .saturating_sub(public.workers_placed.get(seat).copied().unwrap_or(0))
            .saturating_sub(1);
        Self {
            player_count: Some(public.players.len()),
            card_counters: public.card_accumulations.get(&seat),
            max_cards_in_front: Some(max_cards_in_front),
            unplaced_people: Some(unplaced_people),
            ..Self::with_worker_spaces(public.round, public.used_by_player.get(seat))
        }
    }

    pub(crate) fn with_card_counters(
        mut self,
        card_counters: Option<&'a BTreeMap<String, BTreeMap<Good, u32>>>,
    ) -> Self {
        self.card_counters = card_counters;
        self
    }

    /// Attach the whole-table cards-in-front maximum (see
    /// [`CardRequirement::MaxCardsInPlayAnyPlayer`]). Callers that have the
    /// public state pass `Some`; the rest stay `None` and the requirement
    /// fails closed.
    pub(crate) fn with_max_cards_in_front(mut self, max_cards_in_front: Option<u32>) -> Self {
        self.max_cards_in_front = max_cards_in_front;
        self
    }

    pub(crate) fn with_unplaced_people(mut self, unplaced_people: Option<u8>) -> Self {
        self.unplaced_people = unplaced_people;
        self
    }

    pub(crate) fn round(self) -> u8 {
        self.round
    }
}

pub fn can_play(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    round: u8,
    extra_food: u32,
) -> bool {
    can_play_in_context(
        set,
        card,
        player,
        CardPlayContext::without_board(round),
        extra_food,
    )
}

pub(crate) fn can_play_in_context(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    context: CardPlayContext<'_>,
    extra_food: u32,
) -> bool {
    if has_play_cost_expr(card) {
        return affordable_in_round(card, player, context.round(), extra_food)
            && prerequisites_met_in_context(set, card, player, context);
    }
    projected_card_supply(&set.definitions, card, player, extra_food, context, None).is_ok()
        && prerequisites_met_in_context(set, card, player, context)
        && on_play_plows_executable(player, card)
        && on_play_sows_executable(player, card)
        && card.effects.iter().all(|effect| {
            let CardEffect::OnPlayExchangeAnimal {
                give,
                give_amount,
                receive,
                receive_amount,
            } = effect
            else {
                return true;
            };
            // A009 must be able to house the cattle after the sheep leaves.
            // Paying the last sheep can itself free the only usable space.
            let mut projected = player.clone();
            remove_animals_any(&mut projected, *give, *give_amount).is_ok()
                && auto_place_animals_with_capacity(
                    &mut projected,
                    *receive,
                    *receive_amount,
                    &set.definitions,
                )
                .is_ok()
        })
}

/// D028 replaces the selected occupation's printed and special costs with a
/// fixed food occupation cost. Keep the ordinary prerequisite, occupation
/// restriction, pre-cost income/credit, and on-play plow checks, but do not
/// resolve any of the occupation's own cost expressions.
fn replacement_food_supply(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    context: CardPlayContext<'_>,
    food_cost: u32,
) -> Result<crate::model::Supply, String> {
    if !prerequisites_met_in_context(set, card, player, context) {
        return Err("cannot pay card costs or prerequisites are unmet".into());
    }
    if !on_play_plows_executable(player, card) {
        return Err("card's on-play plow is not executable".into());
    }
    let payer = payer_before_card_cost(&set.definitions, card, player, context.card_counters)
        .map_err(String::from)?;
    let mut supply = payer.supply.clone();
    supply.pay(Good::Food, food_cost)?;
    Ok(supply)
}

/// Affordability predicate for the D028 replacement-cost offer. The caller
/// has already selected an occupation from the owner's hand.
pub(crate) fn can_play_replacement_food_in_context(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    context: CardPlayContext<'_>,
    food_cost: u32,
) -> bool {
    card.kind == CardKind::Occupation
        && replacement_food_supply(set, card, player, context, food_cost).is_ok()
}

/// Validate and pay D028's replacement occupation cost without changing the
/// card definition used by the subsequent canonical zone move and dispatch.
pub(crate) fn pay_replacement_food_cost(
    set: &CardSet,
    hand: &mut [String],
    player: &mut Player,
    id: &str,
    context: CardPlayContext<'_>,
    food_cost: u32,
) -> Result<(), String> {
    let card = set.definition(id).ok_or("unknown card")?;
    if card.kind != CardKind::Occupation || !hand.iter().any(|held| held == id) {
        return Err("card is not in the player's hand or is the wrong kind".into());
    }
    let supply = replacement_food_supply(set, card, player, context, food_cost)?;
    player.supply = supply;
    Ok(())
}

/// A002 移動耕作 (Shifting Cultivation) / B068 マメ畑 (Beanfield) / C017
/// 新しい畑 (Newly-Plowed Field): `OnPlayPlowField` resolves through
/// [`crate::engine::auto_plow_fields`], which aborts the whole play with
/// `Err("no empty cell available for plowing")` when the farm cannot take
/// every required field (the play path owns the rollback). A card whose
/// on-play plow cannot be placed is therefore not playable in this context,
/// and every consumer of the predicate — engine space legality, playability
/// hints, and the default AI policies — must reject it before the action is
/// offered. The check runs the engine's own placement on a throwaway clone,
/// so the judgement can never drift from the real play path.
fn on_play_plows_executable(player: &Player, card: &CardDefinition) -> bool {
    let mut projected = player.clone();
    for effect in &card.effects {
        let CardEffect::OnPlayPlowField {
            fields,
            adjacent,
            vegetable_only,
        } = effect
        else {
            continue;
        };
        if crate::engine::auto_plow_fields(&mut projected, *fields, *adjacent, *vegetable_only)
            .is_err()
        {
            return false;
        }
    }
    true
}

/// D008 シダの胞子 (Fern Seeds): the gained grain must be sown immediately
/// onto an empty field the owner chooses (`docs/rule-decisions.md` 2026-12-14
/// D008 semantics). `OnPlaySowCrop` resolves through
/// [`sow_first_empty_field`], which aborts the whole play with
/// `Err("no empty field available to sow")` when no empty field accepts the
/// crop — e.g. the only unplanted field is a B068 マメ畑 vegetable-only field,
/// which rejects grain. A card whose mandatory on-play sow cannot resolve is
/// therefore not playable in this context, mirroring
/// [`on_play_plows_executable`]: the check runs the engine's own resolution on
/// a throwaway clone, so the judgement can never drift from the real play path.
fn on_play_sows_executable(player: &Player, card: &CardDefinition) -> bool {
    let mut projected = player.clone();
    for effect in &card.effects {
        let CardEffect::OnPlaySowCrop { crop, max_fields } = effect else {
            continue;
        };
        if sow_first_empty_field(&mut projected, *crop, *max_fields).is_err() {
            return false;
        }
    }
    true
}

pub(crate) fn pasture_spaces_cover_completed_rounds(player: &Player, round: u8) -> bool {
    player
        .pastures
        .iter()
        .map(|pasture| pasture.cells.len())
        .sum::<usize>()
        >= usize::from(round.saturating_sub(1))
}

#[cfg(test)]
pub(super) fn prerequisites_met(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    round: u8,
) -> bool {
    prerequisites_met_in_context(set, card, player, CardPlayContext::without_board(round))
}

fn prerequisites_met_in_context(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    context: CardPlayContext<'_>,
) -> bool {
    // D048 has a minimum-room prerequisite; ExactRoomCount would reject 4+ rooms.
    if card.id == "D048" && !crate::d_round_and_cooking_ops::civic_facade_can_play(player) {
        return false;
    }
    // E030 子供のおもちゃ: the printed prerequisite 「ちょうど大人2人」 counts
    // ADULTS only — newborns do not (docs/rule-decisions.md 2026-12-14
    // Lane-C Batch C4-3; spec predicate `family_exactly count:2
    // adults_only:true`). No CardRequirement vocabulary expresses an
    // adults-only exact family count, so the check rides the same
    // card-specific gate shape as D048 through the E030 ops helper, which
    // keeps payment, hints and legal actions on one reading.
    if card.id == "E030" {
        let adults = u32::from(player.family.saturating_sub(player.newborns));
        if !crate::housing_family_exceptions_ops::e030_adult_prerequisite_met(adults) {
            return false;
        }
    }
    if player.played_cards.iter().any(|id| id == "D025") {
        use crate::multi_role_card_ops::CardRole;
        return [
            None,
            Some(CardRole::Field),
            Some(CardRole::Occupation),
            Some(CardRole::MajorImprovement),
        ]
        .into_iter()
        .any(|role| prerequisite_rules_met_in_context(set, card, player, context, role));
    }
    prerequisite_rules_met_in_context(set, card, player, context, None)
}

fn prerequisite_rules_met_in_context(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    context: CardPlayContext<'_>,
    d025_role: Option<crate::multi_role_card_ops::CardRole>,
) -> bool {
    use crate::multi_role_card_ops::CardRole;
    let d025_played = player.played_cards.iter().any(|id| id == "D025");
    let base_occupations = occupation_count(set, player);
    let occupations =
        base_occupations + usize::from(d025_played && d025_role == Some(CardRole::Occupation));
    let d025_field_slots: usize = player
        .card_fields
        .iter()
        .filter(|field| field.spec.card_id == "D025")
        .map(|field| field.counts_as_fields())
        .sum();
    let fields = player.fields().saturating_sub(d025_field_slots)
        + if d025_played && d025_role == Some(CardRole::Field) {
            d025_field_slots.max(1)
        } else {
            0
        };
    let major_improvements =
        crate::multi_role_card_ops::major_improvement_count(&set.definitions, player)
            + u32::from(d025_played && d025_role == Some(CardRole::MajorImprovement));
    card.effects.iter().all(|effect| {
        let CardEffect::Prerequisite { rule } = effect else {
            return true;
        };
        match rule {
            CardRequirement::MinimumOccupations(min) => occupations >= usize::from(*min),
            CardRequirement::MaximumOccupations(max) => occupations <= usize::from(*max),
            CardRequirement::MinimumAnimals { animal, number } => {
                player.animal_count(*animal) >= *number
            }
            CardRequirement::MinimumCropFields { crop, number } => {
                player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(cell.tile, Tile::Field { crop: Some(found), .. } if found == *crop)
                            || cell.field_stones > 0
                    })
                    .count()
                    >= usize::from(*number)
            }
            CardRequirement::MinimumFieldsWithCrop { crop, number } => {
                declared_crop_fields_growing(player, *crop) >= u32::from(*number)
            }
            CardRequirement::AnimalCountLess { animal, number } => {
                player.animal_count(*animal) < *number
            }
            CardRequirement::MinimumImprovements(min) => {
                improvement_count_in_front(set, player) >= u32::from(*min)
            }
            CardRequirement::MinimumMajorImprovements(min) => major_improvements >= u32::from(*min),
            CardRequirement::MinimumRound(min) => context.round >= *min,
            CardRequirement::RoundIn(filter) => filter.matches(context.round),
            CardRequirement::WorkerOnSpace(space) => context
                .worker_spaces
                .is_some_and(|spaces| spaces.contains(space)),
            CardRequirement::NoHandDiscard => !player.has_discarded_from_hand,
            CardRequirement::HouseIs(house) => player.house == *house,
            CardRequirement::ExactRoomCount(n) => player.rooms() == usize::from(*n),
            CardRequirement::MinimumSownFields(min) => {
                sown_field_count(player) >= usize::from(*min)
            }
            CardRequirement::ExactFieldCount(n) => player.farm_fields() == usize::from(*n),
            CardRequirement::MaxGood { good, max } => player.supply.get(*good) <= *max,
            CardRequirement::MinimumFields(min) => fields >= usize::from(*min),
            CardRequirement::HasLShapedFields(_) => {
                crate::pass_left_special_ops::has_l_shaped_three_fields(player)
            }
            CardRequirement::MinimumGrainFields(min) => {
                crate::pass_left_special_ops::sown_grain_field_count(player) >= usize::from(*min)
            }
            CardRequirement::MinimumUnusedFarmSpaces(min) => {
                unused_farm_spaces(player) >= usize::from(*min)
            }
            CardRequirement::MinimumFences(min) => player.fences.len() >= usize::from(*min),
            CardRequirement::MinimumPlayers(_) => true,
            CardRequirement::MaximumPlayers(_) => true,
            CardRequirement::PastureCount(n) => player.pastures.len() >= usize::from(*n),
            CardRequirement::PastureCountAtLeastCompletedRounds => {
                pasture_spaces_cover_completed_rounds(player, context.round())
            }
            // A068 アスパラガスの贈り物: empty fields are plowed fields with no
            // crop and no C006 stone (a stone field counts as sown).
            CardRequirement::MinimumEmptyFields(min) => {
                player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(cell.tile, Tile::Field { crop: None, .. })
                            && cell.field_stones == 0
                    })
                    .count()
                    >= usize::from(*min)
            }
            CardRequirement::ExactPastureCount(n) => player.pastures.len() == usize::from(*n),
            CardRequirement::MinimumStables(min) => player.occupied_stables() >= usize::from(*min),
            CardRequirement::HasImprovement(imp) => player.improvements.contains(imp),
            // B031 製陶所の敷地: 前提「製陶所またはその改良進歩」 — any
            // one of the listed improvements satisfies the OR.
            CardRequirement::HasImprovementAnyOf { improvements } => {
                has_any_improvement(player, improvements)
            }
            CardRequirement::HasBakingImprovement => {
                crate::baking_capability::owned_baking_count(set, player) > 0
            }
            CardRequirement::MinimumCardsInFront(min) => {
                base_occupations as u32 + improvement_count_in_front(set, player) >= u32::from(*min)
            }
            CardRequirement::FarmyardAllUsed => player
                .farm
                .iter()
                .all(|cell| !matches!(cell.tile, Tile::Empty) || cell.stable),
            CardRequirement::HasCookingImprovement => {
                crate::vocab_ext_ops::has_cooking_improvement(player)
            }
            // A027 窯置き場 「かまどと調理場両方」: BOTH halves must hold.
            CardRequirement::HasFireplaceAndCookingHearth => {
                let owns_fireplace = player.improvements.contains(&Improvement::Fireplace2)
                    || player.improvements.contains(&Improvement::Fireplace3);
                let owns_hearth = player.improvements.contains(&Improvement::Hearth4)
                    || player.improvements.contains(&Improvement::Hearth5);
                owns_fireplace && owns_hearth
            }
            CardRequirement::ExactCropFields { crop, number } => {
                player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(
                            cell.tile,
                            Tile::Field {
                                crop: Some(found),
                                ..
                            } if found == *crop
                        )
                    })
                    .count()
                    == usize::from(*number)
            }
            CardRequirement::HouseIsNot(house) => player.house != *house,
            CardRequirement::RemainingRoundsExceedUnusedFarmSpaces => {
                crate::cd_special_and_renovate_ops::can_play_sculpture(
                    context.round(),
                    unused_farm_spaces(player) as u32,
                )
            }
            // A010 板張りの小屋: the printed 大きい進歩-only play channel is
            // enforced by the play dispatcher's Replace phase
            // (`handle_prerequisite`), which knows the space the play
            // resolved on. This boardless card-play context cannot
            // attribute the current action space, so it defers here like
            // `MinimumPlayers`/`MaximumPlayers` do (documented on the
            // variant).
            // B018 草地鍬 「ストックに建設資材1」: the D022 reading — a
            // combined wood/clay/reed/stone stock count, not a per-good
            // minimum. Judged at play time, before the printed cost is paid.
            CardRequirement::MinimumBuildingMaterials(min) => {
                crate::predicate_expr::BUILDING_RESOURCES
                    .iter()
                    .map(|&good| player.supply.get(good))
                    .sum::<u32>()
                    >= u32::from(*min)
            }
            // C081 資源拠点 「ストックに葦1と石材1」: per-good stock minimum
            // judged at play time, before the printed cost is paid.
            CardRequirement::ResourceAtLeast { good, number } => {
                player.supply.get(*good) >= *number
            }
            CardRequirement::PlayViaMajorImprovementOnly => true,
            // D021 男児希望: the ledger prerequisite 「家に人物がいない」 — a
            // room without a person, i.e. built rooms strictly exceed the
            // family size at play time (the same empty-room reading the
            // printed effect condition uses).
            CardRequirement::HasEmptyRoom => player.rooms() > usize::from(player.family),
            // C032 張出便所 「いずれかのプレイヤー（あなたを含む）が自分の前に
            // 出しているカードが5枚以上のとき、このカードを出すことができない」:
            // the whole table, the owner included, must stay at or below `max`
            // cards in front. Only a context built from the public state can
            // see the other seats; the boardless context reports `None` and
            // the window stays closed rather than guessing a table.
            // B022: family-size cap, judged before cost payment.
            CardRequirement::MaximumFamilyMembers(max) => player.family <= *max,
            CardRequirement::MaxCardsInPlayAnyPlayer(max) => match context.max_cards_in_front {
                Some(cards_in_front) => cards_in_front <= u32::from(*max),
                None => false,
            },
            // C003 馬車旅行: the owner needs at least one unplaced person.
            // The play validator receives the public quota/placed counts; a
            // boardless context carries neither and fails closed.
            CardRequirement::HasUnplacedPerson => context.unplaced_people.is_some_and(|n| n >= 1),
            CardRequirement::AllAnimalTypes => [
                crate::model::Animal::Sheep,
                crate::model::Animal::Boar,
                crate::model::Animal::Cattle,
            ]
            .iter()
            .all(|animal| player.animal_count(*animal) > 0),
        }
    })
}

pub(super) fn safe_gain(player: &mut Player, good: Good, amount: u32) -> Result<(), String> {
    let next = player
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("card resource overflow")?;
    player.supply.set(good, next);
    Ok(())
}

/// Apply pairs in printed order, retaining each caller's existing overflow diagnostic.
pub(crate) fn gain_per_matching_improvement(
    player: &mut Player,
    pairs: &[(crate::model::Improvement, Good)],
    overflow: &'static str,
) -> Result<(), String> {
    for &(improvement, good) in pairs {
        if player.improvements.contains(&improvement) {
            let next = player.supply.get(good).checked_add(1).ok_or(overflow)?;
            player.supply.set(good, next);
        }
    }
    Ok(())
}

/// Execute one prevalidated card play; the containing Game transaction provides rollback.
/// This function validates the play, pays costs, applies on-play effects (Before phase),
/// moves the card from hand to played, and updates card_points.
/// This is the canonical public API used by evaluation, policy, and unit tests.
pub fn play(
    set: &CardSet,
    hand: &mut Vec<String>,
    player: &mut Player,
    id: &str,
    kind: CardKind,
    round: u8,
    extra_food: u32,
) -> Result<(), String> {
    play_in_context(
        set,
        hand,
        player,
        id,
        kind,
        CardPlayContext::without_board(round),
        extra_food,
    )
}

pub(crate) fn play_in_context(
    set: &CardSet,
    hand: &mut Vec<String>,
    player: &mut Player,
    id: &str,
    kind: CardKind,
    context: CardPlayContext<'_>,
    extra_food: u32,
) -> Result<(), String> {
    play_validate_pay_with_plan(PlayValidatePayArgs {
        set,
        hand,
        player,
        id,
        kind,
        context,
        extra_food,
        substitution_plan: None,
        cost_option: None,
        e123_stacks: None,
    })?;
    let card = set.definition(id).ok_or("unknown card")?;
    // Apply on-play (Before phase) effects
    apply_on_play_effects_at_round(set, player, id, Some(context.round))?;
    if let Some(player_count) = context.player_count {
        apply_player_count_play_gains(set, player, id, player_count)?;
    }
    // Move card from hand to played via the single canonical implementation
    crate::card_zones::hand_to_played(hand, player, id).map_err(|e| e.to_string())?;
    update_card_points_on_play(player, card.points)
}

pub(crate) struct PlayValidatePayArgs<'a> {
    pub set: &'a CardSet,
    pub hand: &'a mut [String],
    pub player: &'a mut Player,
    pub id: &'a str,
    pub kind: CardKind,
    pub context: CardPlayContext<'a>,
    pub extra_food: u32,
    pub substitution_plan: Option<&'a crate::model::CostSubstitutionPlan>,
    pub cost_option: Option<usize>,
    pub e123_stacks: Option<&'a mut crate::card_stack::CardStackRegistry>,
}

/// Boardless low-level helper for card-effect fixtures.
pub(crate) fn play_validate_pay(
    set: &CardSet,
    hand: &mut [String],
    player: &mut Player,
    id: &str,
    kind: CardKind,
    round: u8,
    extra_food: u32,
) -> Result<(), String> {
    play_validate_pay_with_plan(PlayValidatePayArgs {
        set,
        hand,
        player,
        id,
        kind,
        context: CardPlayContext::without_board(round),
        extra_food,
        substitution_plan: None,
        cost_option: None,
        e123_stacks: None,
    })
}

/// Validate and pay only. The engine handles effects, zone movement, and rollback.
pub(crate) fn play_validate_pay_with_plan(args: PlayValidatePayArgs<'_>) -> Result<(), String> {
    let PlayValidatePayArgs {
        set,
        hand,
        player,
        id,
        kind,
        context,
        extra_food,
        substitution_plan,
        cost_option,
        mut e123_stacks,
    } = args;
    let card = set.definition(id).ok_or("unknown card")?;
    // Play-channel gate. A MultiType card (D025 魔女の踊り場) is playable ONLY
    // via the minor-improvement action (「小さい進歩」アクション限定; docs/
    // rule-decisions.md 2026-12-14 Lane-C Batch C0, spec D025-multi-role), so
    // it rides the `MinorImprovement` channel and never the occupation one.
    let channel_matches = card.kind == kind
        || matches!(
            (card.kind, kind),
            (CardKind::MultiType, CardKind::MinorImprovement)
        );
    if !channel_matches || !hand.iter().any(|x| x == id) {
        return Err("card is not in the player's hand or is the wrong kind".into());
    }
    if !prerequisites_met_in_context(set, card, player, context) {
        return Err("cannot pay card costs or prerequisites are unmet".into());
    }
    if !has_play_cost_expr(card) {
        if let Some(idx) = cost_option {
            if idx != 0 {
                return Err("play cost option index out of range".into());
            }
        }
        // E123 Resource Hoarder (minor-improvement plays only): the card's
        // top goods pay into the already-discounted cost before the
        // personal supply. `projected_card_supply` below would pay the
        // whole cost from the personal supply, so for an E123 owner we pay
        // here and skip that re-payment by crediting back the card-paid
        // portion is unnecessary \u2014 instead we compute the residual after
        // the stack payment and assign it directly.
        let mut paid_wood = 0;
        let mut e123_handled = false;
        let mut e123_supply = player.supply.clone();
        if kind == CardKind::MinorImprovement {
            if let Some(stacks) = e123_stacks.as_mut() {
                if crate::cards::per_card_generated::e123::owns_e123(player) {
                    let costs = payable_costs_with_plan(
                        card,
                        player,
                        extra_food,
                        Some(context.round()),
                        substitution_plan,
                    )?;
                    let mut supply = player.supply.clone();
                    e123_handled = crate::cards::per_card_generated::e123::try_pay_with_e123(
                        stacks,
                        player,
                        &mut supply,
                        &costs,
                    )?;
                    paid_wood = costs.get(&Good::Wood).copied().unwrap_or_default();
                    e123_supply = supply;
                }
            }
        }
        if e123_handled {
            player.supply = e123_supply;
        } else {
            (player.supply, paid_wood) = projected_card_payment(
                &set.definitions,
                card,
                player,
                extra_food,
                context,
                substitution_plan,
            )?;
        }
        if card.id == "D082" {
            let animal_cost = crate::field_sow_occ_ops::AnimalPlayCost::d082_hunting_trophy();
            let mode = if crate::field_sow_occ_ops::can_pay_animal_play_cost(
                player,
                &animal_cost,
                crate::field_sow_occ_ops::AnimalPaymentMode::Cook,
            ) {
                crate::field_sow_occ_ops::AnimalPaymentMode::Cook
            } else {
                crate::field_sow_occ_ops::AnimalPaymentMode::ReturnToSupply
            };
            crate::field_sow_occ_ops::pay_animal_play_cost(player, &animal_cost, mode)?;
        }
        if kind == CardKind::MinorImprovement {
            super::per_card_generated::d074::record_payment(player, paid_wood);
        }
        return Ok(());
    }
    let raw_options = raw_card_cost_options(card, context.round());
    if raw_options.is_empty() {
        return Err("card cannot be played in this round".into());
    }
    let chosen = if let Some(idx) = cost_option {
        let raw = raw_options
            .get(idx)
            .ok_or_else(|| "play cost option index out of range".to_string())?;
        resolve_single_option_for_player(card, player, extra_food, raw)
            .ok_or("cannot pay selected card cost option")?
    } else {
        raw_options
            .iter()
            .find_map(|raw| resolve_single_option_for_player(card, player, extra_food, raw))
            .ok_or("cannot pay card costs or prerequisites are unmet")?
    };
    pay_resolved_cost_option(player, &chosen)?;
    if kind == CardKind::MinorImprovement {
        let paid_wood = chosen.goods.get(&Good::Wood).copied().unwrap_or_default();
        super::per_card_generated::d074::record_payment(player, paid_wood);
    }
    Ok(())
}

#[cfg(test)]
mod d025_role_tests {
    use super::*;
    use crate::cards::{CardRequirement, CardSet, PostPlayDestination};
    use crate::model::{Player, Tile};

    fn test_card(effects: Vec<CardEffect>) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: "D025_TEST_PREREQ".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects,
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn test_set() -> CardSet {
        let mut definitions = vec![
            crate::multi_role_card_ops::d025_definition(),
            CardDefinition {
                use_limit: None,
                id: "OCC_FILLER".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            },
        ];
        for id in ["MIN_FIELD", "MIN_OCC", "MIN_MAJOR", "MIN_BOTH"] {
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        CardSet { definitions }
    }

    #[test]
    fn d025_counts_at_most_one_role_in_a_single_prerequisite_check() {
        let set = test_set();
        let mut player = Player::new(0, 0);
        player.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.played_cards.push("D025".to_owned());
        crate::multi_role_card_ops::register_on_play_card_field(&mut player, "D025")
            .expect("register D025 field");

        let fields_only = test_card(vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumFields(2),
        }]);
        assert!(prerequisites_met(&set, &fields_only, &player, 1));

        let occupation_only = test_card(vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(1),
        }]);
        assert!(prerequisites_met(&set, &occupation_only, &player, 1));

        let major_only = test_card(vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumMajorImprovements(1),
        }]);
        assert!(prerequisites_met(&set, &major_only, &player, 1));

        let combined = test_card(vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumFields(2),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
        ]);
        assert!(
            !prerequisites_met(&set, &combined, &player, 1),
            "D025 cannot be both the 2nd field and the 1st occupation"
        );

        player.played_cards.push("OCC_FILLER".to_owned());
        assert!(
            prerequisites_met(&set, &combined, &player, 1),
            "a real occupation frees D025 to cover the field role"
        );
    }
}

#[cfg(test)]
#[test]
fn a009_requires_cattle_capacity_after_paying_the_sheep() {
    use crate::card_animal_hold::{CardAnimalHolding, SlotCapacity, SlotKind};

    let mut player = Player::new(0, 0);
    let mut holding = CardAnimalHolding::new("test", SlotKind::Mixed, SlotCapacity::Fixed(2));
    holding.animals = vec![Animal::Boar, Animal::Sheep];
    player.card_animal_holdings.push(holding);
    remove_animals_any(&mut player, Animal::Sheep, 1).unwrap();
    assert_eq!(player.card_animal_holdings[0].animals, vec![Animal::Boar]);

    player.pet = Some(Animal::Boar);
    player.farm[3].stable = true;
    player.farm[3].stable_animal = Some(Animal::Sheep);
    player.farm[3].stable_extra = 1;
    let set = crate::cards::card_set_for_game(2, true);
    let card = set.definition("A009").unwrap();
    assert!(!can_play(&set, card, &player, 6, 0));
    remove_animals_any(&mut player, Animal::Sheep, 1).unwrap();
    assert_eq!(player.farm[3].stable_extra, 0);
    assert_eq!(player.farm[3].stable_animal, Some(Animal::Sheep));
    assert!(can_play(&set, card, &player, 6, 0));
}
