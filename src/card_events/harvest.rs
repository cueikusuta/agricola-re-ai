use super::*;

// E061: unconditional gain at the start of each harvest.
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

// D061: gain only with enough fields sown with the specified crop.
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

// D153: at the start of the 1st/2nd/.../6th harvest, gain 1 bonus point
// if at least 1/2/.../6 grain fields exist.
pub(super) fn handle_harvest_start_gain_bonus_point_if_grain_fields_at_least_harvest_index(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    let harvest_idx = crate::harvest::harvest_index_for_round(ctx.round)
        .ok_or("HarvestStart trigger on non-harvest round")?;
    // harvest_idx is 0-indexed (0 for round 4, ..., 5 for round 14)
    let threshold = (harvest_idx + 1) as u8;

    let p = &mut ctx.player;
    let field_count = p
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
        .count() as u8;

    if field_count >= threshold {
        p.bonus_points += 1;
    }
    Ok(EffectResult::Resolved)
}

// D065 麦ふるい (Grain Sieve): during the harvest field phase, if the grain
// gained THIS field phase (pre-harvest equal to the number of grain fields
// with a growing crop) is at least `threshold`, gain `amount` of `good`.
// The engine's field phase (`harvest.rs::harvest_fields`) harvests exactly
// one grain per growing grain field AFTER this dispatch fires, so counting
// grain fields with `remaining >= 1` here equals the grain this phase yields.
// The count is per FIELD, not per remaining unit: a field with
// `remaining: 2` still yields exactly one grain this harvest. The generic
// condition scan reports the effect as triggerable on `EventKind::Harvest`;
// the threshold check needs farm state, so it happens here.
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

pub(super) fn handle_after_harvest_bake_gain(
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

pub(super) fn handle_harvest_field_gain(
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
        crate::cards::HarvestFieldRule::MixedFields => u32::from(crate::cards::has_mixed_fields(p)),
        crate::cards::HarvestFieldRule::VegetablesHarvested => crate::cards::vegetable_yield(p),
        crate::cards::HarvestFieldRule::HasWheatField => u32::from(p.has_growing_wheat_field()),
        crate::cards::HarvestFieldRule::FieldCountThresholds {
            thresholds,
            amounts,
        } => crate::cards::harvest_field_count_reward(p, thresholds, amounts),
        crate::cards::HarvestFieldRule::LastGrainTaken
        | crate::cards::HarvestFieldRule::LastVegetableTaken => {
            let crop = if rule == &crate::cards::HarvestFieldRule::LastGrainTaken {
                Crop::Grain
            } else {
                Crop::Vegetable
            };
            p.fields_with_last_crop(crop)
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
        crate::cards::HarvestFieldRule::GrainFieldsGrowing => crate::cards::grain_fields_growing(p),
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
        crate::cards::HarvestFieldRule::CattleThresholds => {
            match p.animal_count(crate::model::Animal::Cattle) {
                0 => 0,
                1..=2 => 1,
                3..=4 => 2,
                _ => 3,
            }
        }
        // B039 機織り機 (Loom): 1/4/7+ sheep -> 1/2/3 food, single
        // highest tier (the printed card pays once per field phase).
        crate::cards::HarvestFieldRule::SheepThresholds => {
            match p.animal_count(crate::model::Animal::Sheep) {
                0 => 0,
                1..=3 => 1,
                4..=6 => 2,
                _ => 3,
            }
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
pub(super) fn handle_harvest_field_points_if_farmyard_full(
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
pub(super) fn handle_after_harvest_gain(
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
pub(super) fn handle_after_harvest_gain_if_at_least(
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

// E099 無関心な親 (Uncaring Parents): bonus-point gain at the end of each
// harvest while the owner lives in a house of the printed material (stone).
// The generic condition scan already verified the site
// (EventKind::AfterHarvestComplete), the harvest round and the house
// material; the handler re-checks the house and only grants the points to
// `Player::bonus_points`. Printed `card_points` is deliberately untouched —
// it must always equal the sum of printed points of played cards (same
// pattern as `handle_work_phase_start_gain_points_if_resources` for E100).
pub(super) fn handle_after_harvest_gain_points_if_house(
    ctx: &mut DispatchContext<'_>,
    house: &House,
    points: u32,
) -> Result<EffectResult, String> {
    if ctx.player.house == *house {
        let add = i32::try_from(points).map_err(|_| "bonus point overflow".to_owned())?;
        let p = &mut ctx.player;
        let next = p
            .bonus_points
            .checked_add(add)
            .ok_or("bonus point overflow")?;
        p.bonus_points = next;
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
pub(super) fn handle_after_harvest_choose_gain_if_at_least(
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

// C113 冬場の管理人 (Winter Caretaker): optional purchase at the end of
// each harvest — pay exactly `cost_amount` of `cost` (printed: 2 food) to
// buy `gain_amount` of `gain` (printed: 1 vegetable), once per harvest.
// The harvest tail has no player-decision channel (`pause_permitted:
// false`; a pending decision created there has no resolution window — PR
// #385 review finding (c)), so the fixed engine policy applies (B009 むち /
// C103 青果商 family): the purchase happens exactly when the owner can pay
// the full cost; an unaffordable purchase spends nothing (never a partial
// payment). The exchange is atomic: the payment is applied on a supply
// copy and committed only when it holds.
pub(super) fn handle_after_harvest_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    cost: &Good,
    cost_amount: u32,
    gain: &Good,
    gain_amount: u32,
) -> Result<EffectResult, String> {
    if ctx.player.supply.get(*cost) < cost_amount {
        return Ok(EffectResult::Resolved);
    }
    let mut paid = ctx.player.supply.clone();
    paid.pay(*cost, cost_amount)?;
    let p = &mut ctx.player;
    let next = paid
        .get(*gain)
        .checked_add(gain_amount)
        .ok_or("resource overflow")?;
    // Commit the payment only now that the gain side has been validated.
    let mut committed = paid;
    committed.set(*gain, next);
    p.supply = committed;
    Ok(EffectResult::Resolved)
}

// A118 樹木庭師 (Treegardener): optional exchange during harvest field
// phase. If the owner has at least `cost_amount` of `cost`, they may pay
// it to gain `gain_amount` of `gain`. This creates a PendingDecision
// (Custom kind) so the player chooses whether to execute the exchange.
pub(super) fn handle_harvest_field_optional_exchange(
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
        Ok(EffectResult::Pending(Box::new(decision)))
    } else {
        Ok(EffectResult::Resolved)
    }
}

pub(super) fn handle_before_final_harvest_take_board_building_resources(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    if ctx.round != 14 {
        return Ok(EffectResult::Resolved);
    }
    let is_building_res = |g: Good| matches!(g, Good::Wood | Good::Clay | Good::Reed | Good::Stone);
    if let Some(accums) = ctx.accumulations.as_deref_mut() {
        let mut to_take: Vec<(Space, Good, u32)> = Vec::new();
        for (&space, &amount) in accums.iter() {
            if amount > 0 {
                if let Some((good, _)) = space.accumulation_for(ctx.player_count) {
                    if is_building_res(good) {
                        to_take.push((space, good, amount));
                    }
                }
            }
        }
        for (space, good, amount) in to_take {
            accums.remove(&space);
            ctx.player.supply.gain(good, amount);
        }
    }
    if let Some(extra) = ctx.space_extra_goods.as_deref_mut() {
        for goods_map in extra.values_mut() {
            for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
                if let Some(amount) = goods_map.remove(&good) {
                    if amount > 0 {
                        ctx.player.supply.gain(good, amount);
                    }
                }
            }
        }
        extra.retain(|_, m| !m.is_empty());
    }
    Ok(EffectResult::Resolved)
}
