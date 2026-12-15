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

/// A030 パン焼き天板 (Baking Sheet): after each Bake Bread action the owner MAY
/// spend `give_amount` of `give` to gain `receive_amount` of `receive` and
/// `points` bonus points (spec `optional: true`, `decision_owner: owner`,
/// `frequency: every_use`).
///
/// Two paths:
/// 1. `ctx.pause_permitted` — the owner chooses. The handler returns a
///    `PendingKind::Custom { type: "after_bake_optional_exchange" }` decision
///    carrying the printed parameters; the engine commits the paused state and
///    the resolution ([`apply_after_bake_optional_exchange_decision`]) applies
///    or declines the trade. `PendingKind::default_resolution` records
///    `confirmed: true` as the headless default, so a caller that cannot
///    propagate the pause still has a legal answer.
/// 2. `!ctx.pause_permitted` — the dispatch cannot carry a pause
///    (the >=2-trigger fallback and the chosen-order executor that runs inside
///    an existing resolution). The printed trade is only offered when the
///    owner can pay and its value is printed data, so the deterministic
///    branch takes it inline. Declining here would silently drop a printed
///    benefit on the AI / headless path, and returning `Pending` would break
///    the chosen-order resolution (that executor rejects a nested decision).
///
/// An owner who cannot pay (0 grain for A030) never trades and never raises a
/// decision: the trade would be illegal and the board change must stay empty
/// (data/bga-card-tests A030-not-triggered).
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_bake_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
    points: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !trigger.baked || trigger.site != crate::registry::EventKind::Bake {
        return Ok(EffectResult::Resolved);
    }
    // The printed exchange is optional and needs the cost in stock; with
    // nothing to pay there is nothing to decide and nothing to change.
    if ctx.player.supply.get(*give) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    // The parameters ride in the kind payload (the phase scan overwrites
    // `context` with its resume bookkeeping, the same reason B063 keeps its
    // parameters there).
    let payload = serde_json::json!({
        "type": "after_bake_optional_exchange",
        "card": card_id,
        "give_good": give,
        "give_amount": give_amount,
        "receive_good": receive,
        "receive_amount": receive_amount,
        "points": points,
    });
    if !ctx.pause_permitted {
        apply_after_bake_optional_exchange_decision(&payload, ctx.player, true)?;
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0, // stamped by the engine
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload,
        },
        String::new(), // stamped by the engine
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(decision))
}

/// Apply (or decline) the optional bake exchange of
/// [`handle_after_bake_optional_exchange`]. Shared by the engine's resolution
/// arm (`Game::apply_pending_resolution`) and the synthetic dispatch harnesses,
/// so both paths apply identical behavior. The parameters are read from the
/// engine-written `Custom` payload; a missing or unknown field is a hard error
/// rather than a silent drop.
pub fn apply_after_bake_optional_exchange_decision(
    payload: &serde_json::Value,
    player: &mut Player,
    confirmed: bool,
) -> Result<(), String> {
    if !confirmed {
        return Ok(());
    }
    let give_good: Good = payload
        .get("give_good")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .ok_or("after-bake optional decision missing give_good")?;
    let give_amount = payload
        .get("give_amount")
        .and_then(|v| v.as_u64())
        .ok_or("after-bake optional decision missing give_amount")? as u32;
    let receive_good: Good = payload
        .get("receive_good")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .ok_or("after-bake optional decision missing receive_good")?;
    let receive_amount = payload
        .get("receive_amount")
        .and_then(|v| v.as_u64())
        .ok_or("after-bake optional decision missing receive_amount")?
        as u32;
    let points = payload.get("points").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    player.supply.pay(give_good, give_amount)?;
    let next = player
        .supply
        .get(receive_good)
        .checked_add(receive_amount)
        .ok_or("resource overflow")?;
    player.supply.set(receive_good, next);
    let next_points = player
        .bonus_points
        .checked_add(i32::try_from(points).map_err(|_| "bonus points overflow")?)
        .ok_or("bonus points overflow")?;
    player.bonus_points = next_points;
    Ok(())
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
        Ok(EffectResult::Pending(decision))
    } else {
        Ok(EffectResult::Resolved)
    }
}
