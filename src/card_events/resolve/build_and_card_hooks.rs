//! Build, renovation, and card-hook effect resolution.
//! Extracted mechanically from `src/card_events/resolve.rs` (Issue #3409) with no behavior changes.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_build_and_card_hooks(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    _all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    Ok(match effect {
        // Never fires via the generic phase scan (see
        // effect_condition_holds); dispatch_play's after-play scan owns it.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
        // Never fires via the generic phase scan; dispatch_play's after-play
        // scan for improvements owns it.
        CardEffect::AfterImprovementPlayedGain { .. } => EffectResult::Resolved,
        CardEffect::AfterOccupationGain { .. } => EffectResult::Resolved,
        // E163 女パトロン: dispatch_play's after-occupation scan owns the
        // mandatory building-resource choice (PendingKind::ChooseGain), so the
        // generic phase scan resolves as a no-op (never a second grant).
        CardEffect::AfterOccupationChooseGain { .. } => EffectResult::Resolved,
        CardEffect::AfterOccupationBuildStableAtCounts { .. } => EffectResult::Resolved,
        // Never fires via the generic phase scan; dispatch_play's
        // occupation-play scan owns the B025 bake grant (PendingKind::BakeBread).
        CardEffect::AfterOccupationBakeBread => EffectResult::Resolved,
        // D126 畑の耕作者: the stack lives in `PublicState::card_stacks` and is
        // created by the engine's play executor, so the dispatcher resolves it
        // as a no-op (never a double creation). C081 資源拠点's multiset
        // sibling behaves identically.
        CardEffect::CardStackLoad { .. } | CardEffect::CardStackLoadMultiset { .. } => {
            EffectResult::Resolved
        }
        CardEffect::AdditionalPlayCostInRounds { .. }
        | CardEffect::PlayCostPerFamilyMember { .. } => EffectResult::Resolved,
        CardEffect::Prerequisite { rule } => {
            handle_prerequisite(ctx, player, card_id, rule, trigger_data)?
        }
        CardEffect::PlayCost { .. } => EffectResult::Resolved,
        CardEffect::BeforeWorkerGainIfRevealedInRounds {
            rounds,
            good,
            amount,
        } => handle_before_worker_gain_if_reveal(ctx, good, *amount, rounds, trigger_data)?,
        CardEffect::BeforeWorkerGainIfMostRecentRoundCard { good, amount } => {
            handle_before_worker_gain_if_most_recent(ctx, good, *amount, trigger_data)?
        }
        CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard {
            options,
            bonus_good,
            bonus_amount,
        } => handle_before_worker_choice_and_gain_if_most_recent(
            ctx,
            options,
            bonus_good,
            *bonus_amount,
            trigger_data,
        )?,
        CardEffect::AfterBuildRoomOptionalFamilyGrowth {
            wood_cost,
            grain_cost,
        } => handle_after_build_room_optional_family_growth(ctx, card_id, *wood_cost, *grain_cost)?,
        CardEffect::AfterRoomBuildGain {
            house,
            good,
            amount,
        } => {
            if let Some(previous) = &trigger_data.previous_player {
                award_room_build_gain(previous, ctx.player, *house, *good, *amount)?;
            }
            EffectResult::Resolved
        }
        CardEffect::AfterRoomBuildDiscountedImprovementAction { discount } => {
            handle_after_room_build_discounted_improvement_action(
                ctx,
                card_id,
                *discount,
                trigger_data,
            )?
        }
        // D081 屋根梯子 (Roof Ladder): fixed 1-stone gain after each
        // renovation; unconditional once the condition holds.
        CardEffect::AfterRenovationGain { good, amount } => {
            handle_after_renovation_gain(ctx, good, *amount, trigger_data)?
        }
        // B168 牧畜の達人 (Pasture Master): 1 extra animal of the species
        // kept in each stabled pasture after each renovation.
        CardEffect::AfterRenovationGainPerStabledPasture {
            animals_per_pasture,
        } => handle_after_renovation_gain_per_stabled_pasture(
            ctx,
            *animals_per_pasture,
            trigger_data,
        )?,
        // B076 天井: the owner's next renovation removes this card's
        // remaining round-space deliveries.
        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => {
            handle_after_renovation_cancel_own_round_space_deliveries(ctx, card_id, trigger_data)?
        }
        CardEffect::AfterRenovationPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        } => handle_after_renovation_place_on_round_spaces(
            ctx,
            card_id,
            good,
            *amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { targets, payloads } => {
            if let Some(pattern) = crate::model::RoundSpacePayloads::from_slice(payloads) {
                crate::model::schedule_round_space_deliveries(
                    ctx.player, ctx.round, card_id, targets, &pattern,
                );
            }
            EffectResult::Resolved
        }
        CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating {
            good,
            amount,
            rounds,
        } => handle_after_renovation_place_on_round_spaces_repeating(
            ctx,
            card_id,
            good,
            *amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterRoomBuildPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        } => {
            // A111 壁装飾人: the printed room-building reward is optional
            // (`optional: true`, decision owner). Present the owner's choice
            // when the dispatcher can pause; headless callers keep the
            // deterministic default (accept) through PendingKind's default.
            if card_id == "A111" {
                let kind = crate::pending::PendingKind::A111RoomBuildRoundFood {
                    source_card: card_id.to_owned(),
                    trigger_round: ctx.round,
                    good: *good,
                    amount: *amount,
                    rounds: *rounds,
                };
                EffectResult::Pending(Box::new(PendingDecision::new(
                    0,
                    ctx.card_owner,
                    kind,
                    String::new(),
                    serde_json::json!({ "card": card_id }),
                )))
            } else {
                let current = ctx.round;
                for offset in 1..=*rounds {
                    ctx.player.schedule_round_space_delivery(
                        current + offset,
                        card_id,
                        crate::model::RoundSpacePayload::Good {
                            good: *good,
                            amount: *amount,
                        },
                    );
                }
                EffectResult::Resolved
            }
        }
        CardEffect::AfterMajorImprovementPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        } => {
            let current = ctx.round;
            for offset in 1..=*rounds {
                ctx.player.schedule_round_space_delivery(
                    current + offset,
                    card_id,
                    crate::model::RoundSpacePayload::Good {
                        good: *good,
                        amount: *amount,
                    },
                );
            }
            EffectResult::Resolved
        }
        CardEffect::AfterRenovationInRounds {
            rounds,
            house,
            goods,
            points,
            once_per_game,
        } => handle_after_renovation_in_rounds(
            ctx,
            card_id,
            rounds,
            *house,
            goods,
            *points,
            *once_per_game,
            trigger_data,
        )?,
        // B016 解体ハンマー (Mining Hammer): optional wood-0 stable
        // after each renovation, decided through a PendingDecision
        // (or declined when this dispatch cannot carry a decision).
        CardEffect::AfterRenovationBuildStable { free_stables } => {
            handle_after_renovation_build_stable(ctx, *free_stables, trigger_data, card_id)?
        }
        CardEffect::AfterRenovationOptionalExchange {
            give,
            give_amount,
            receive,
            receive_amount,
            bonus_points,
        } => {
            if !ctx.pause_permitted
                || !renovation_qualifies(ctx.player, trigger_data)
                || ctx.player.supply.get(*give) < *give_amount
            {
                EffectResult::Resolved
            } else {
                EffectResult::Pending(Box::new(crate::pending::PendingDecision::new(
                    0,
                    ctx.card_owner,
                    crate::pending::PendingKind::RenovationExchange {
                        source_card: card_id.to_owned(),
                        give: *give,
                        give_amount: *give_amount,
                        receive: *receive,
                        receive_amount: *receive_amount,
                        bonus_points: *bonus_points,
                    },
                    String::new(),
                    serde_json::json!({ "card": card_id }),
                )))
            }
        }
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
            min_round,
            max_round,
            food,
            points,
        } => handle_after_renovation_food_and_points_if_round_in_range(
            ctx,
            *min_round,
            *max_round,
            *food,
            *points,
            trigger_data,
        )?,
        // AfterAnyWorkerGain / AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::BeforeWorkerGainIfAccumulatedWood { .. }
        | CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterOwnFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterWorkerMoveSamePersonToOtherSpace { .. }
        | CardEffect::AfterWorkerMoveSamePersonToChoiceSpace { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterOtherPlayerRenovationClaimPlacedPair
        | CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
        | CardEffect::AfterAnyWorkerQuarryGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. }
        | CardEffect::AfterAnyWorkerBonusPoints { .. } => {
            panic!(
                "{:?} should be handled in special dispatch, not generic phase resolution",
                effect
            )
        }
        CardEffect::WorkPhaseStartOptionalExchange {
            give,
            give_amount,
            receive,
            require_good,
            require_amount,
        } => handle_work_phase_start_optional_exchange(
            ctx,
            *give,
            *give_amount,
            receive,
            *require_good,
            *require_amount,
        )?,
        CardEffect::WorkPhaseStartGain {
            good,
            amount,
            house,
            rooms,
        } => handle_work_phase_start_gain(ctx, *good, *amount, house, rooms)?,
        CardEffect::WorkPhaseStartGainPointsIfResources {
            required_goods,
            points,
        } => handle_work_phase_start_gain_points_if_resources(ctx, required_goods, *points)?,
        CardEffect::AfterRenovationRestockCard { good, refill_to } => {
            handle_after_renovation_restock_card(ctx, player, card_id, good, *refill_to)?
        }
        CardEffect::CardEmptyTrigger { good, effect } => {
            handle_card_empty_trigger(ctx, player, card_id, good, effect, trigger_data)?
        }
        CardEffect::CardThresholdTrigger {
            good,
            threshold,
            effect,
        } => handle_card_threshold_trigger(
            ctx,
            player,
            card_id,
            good,
            *threshold,
            effect,
            trigger_data,
        )?,
        CardEffect::BuildFenceFreeFromCard { max } => {
            handle_build_fence_free_from_card(ctx, player, card_id, *max, trigger_data)?
        }
        CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. } => EffectResult::Resolved,
        CardEffect::AfterMajorImprovementPlaceOnCard { good, amount } => {
            handle_after_major_improvement_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::AfterCraftMajorImprovementPlayOccupations {
            improvements,
            max_count,
        } => handle_after_craft_major_improvement_play_occupations(
            ctx,
            player,
            card_id,
            improvements,
            *max_count,
            trigger_data,
        )?,
        CardEffect::AfterRoomBuildPlaceOnCard { good, amount } => {
            handle_after_room_build_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. } => EffectResult::Resolved,
        // D080 レンガハンマー (AfterImprovementGainIfPrintedCost): the owner's
        // minor play is settled by `dispatch_play`'s after-play scan and the
        // owner's major build by
        // `engine::grant_after_improvement_printed_cost_gain`, so the phase
        // scan resolves as a no-op (never a second grant).
        CardEffect::AfterImprovementGainIfPrintedCost { .. } => EffectResult::Resolved,
        CardEffect::AfterImprovementGain { good, amount, .. } => {
            if trigger_data.site == EventKind::ClayConstruction
                && trigger_data.improvement.is_some()
            {
                let p = &mut ctx.player;
                let next = p
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                p.supply.set(*good, next);
            }
            EffectResult::Resolved
        }
        CardEffect::AfterImprovementChooseGain { options } => {
            if trigger_data.site == EventKind::ClayConstruction
                && trigger_data.improvement.is_some()
            {
                let kind = crate::pending::PendingKind::ChooseGain {
                    source_card: card_id.to_string(),
                    options: options
                        .iter()
                        .map(|&(good, amount)| crate::pending::GainOption { good, amount })
                        .collect(),
                };
                let decision = crate::pending::PendingDecision::new(
                    0,
                    player,
                    kind,
                    String::new(),
                    serde_json::json!({ "card": card_id }),
                );
                EffectResult::Pending(Box::new(decision))
            } else {
                EffectResult::Resolved
            }
        }
        CardEffect::AfterFenceBuildStable { amount, wood_cost } => {
            handle_after_fence_build_stable(ctx, card_id, *amount, *wood_cost, trigger_data)?
        }
        CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { amount } => {
            if *amount > 0 && trigger_data.site == EventKind::WorkerPlaced {
                if let Some(previous) = trigger_data.previous_player.as_ref() {
                    if previous.played_cards.iter().any(|id| id == card_id) {
                        let built = ctx
                            .player
                            .fences
                            .len()
                            .saturating_sub(previous.fences.len())
                            .min(14);
                        let payload = crate::model::RoundSpacePayload::Good {
                            good: crate::model::Good::Food,
                            amount: *amount,
                        };
                        for offset in 1..=built {
                            let Some(target) = ctx.round.checked_add(offset as u8) else {
                                break;
                            };
                            if target <= ctx.round || target > 14 {
                                break;
                            }
                            ctx.player
                                .schedule_round_space_delivery(target, card_id, payload);
                        }
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterFenceBuildExchange {
            wood_amount,
            fence_amount,
            food_amount,
            points,
        } => handle_after_fence_build_exchange(
            ctx,
            card_id,
            *wood_amount,
            *fence_amount,
            *food_amount,
            *points,
            trigger_data,
        )?,
        CardEffect::AfterFencePlaceSheepOnLargePasture { min_spaces, amount } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_cells: std::collections::BTreeSet<usize> = prev
                    .pastures
                    .iter()
                    .flat_map(|p| p.cells.iter().copied())
                    .collect();
                for idx in 0..ctx.player.pastures.len() {
                    let matches = crate::fence_and_stable_triggers::is_newly_created_pasture(
                        &ctx.player.pastures[idx].cells,
                        &prev_cells,
                        *min_spaces as usize,
                    );
                    if matches
                        && (ctx.player.pastures[idx].animal.is_none()
                            || ctx.player.pastures[idx].animal == Some(Animal::Sheep))
                    {
                        let cap = ctx.player.pasture_capacity(&ctx.player.pastures[idx]);
                        let cur = ctx.player.pastures[idx].quantity;
                        let add = (*amount).min(cap.saturating_sub(cur));
                        if add > 0 {
                            ctx.player.pastures[idx].animal = Some(Animal::Sheep);
                            ctx.player.pastures[idx].quantity = cur + add;
                        }
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterFenceNewPastureGain { good, amount } => {
            let key = format!("{card_id}:once_per_work_phase:{player}");
            if !ctx.card_uses.contains_key(&key) {
                grant_goods_and_points(ctx.player, &[(*good, *amount)], 0)?;
                *ctx.card_uses.entry(key).or_insert(0) += 1;
            }
            EffectResult::Resolved
        }
        CardEffect::AfterOccupationPlayOrderReward { .. } => EffectResult::Resolved,
        _ => {
            return Err(format!(
            "internal error: unexpected effect routed to resolve_build_and_card_hooks: {effect:?}"
        ))
        }
    })
}

/// A131 工芸指南 (Craft Teacher): after the owner builds one of the printed
/// 家具製作所 (Joinery) / 製陶所 (Pottery) / カゴ製作所 (Basketmaker's
/// Workshop) major improvements, offer up to `max_count` (2) cost-free
/// occupation plays through
/// `PendingKind::AfterCraftImprovementPlayOccupation`. The printed
/// 「〜出せる」 is optional, so the offer only opens when the dispatch can
/// represent a pause and at least one hand occupation is actually playable
/// at fee 0 (the B028 offer gate: E115's `can_perform` check applied to the
/// fee-0 occupation play — an occupation whose printed prerequisites are
/// unmet cannot be played even for free, so opening the offer for it would
/// only surface a rejected resolution). When the dispatch cannot represent
/// a pause (one-shot headless apply) the optional effect resolves without a
/// decision instead of forcing the auto-decline round-trip through the
/// post-work pause machinery; a decline is a no-op either way, and
/// interactive callers (pause permitted) still pause for the owner's
/// accept/decline. The headless default in
/// `PendingKind::default_resolution` declines, so both paths agree.
#[allow(clippy::too_many_arguments)]
fn handle_after_craft_major_improvement_play_occupations(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    improvements: &[crate::model::Improvement],
    max_count: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::ClayConstruction || max_count == 0 {
        return Ok(EffectResult::Resolved);
    }
    let Some(built) = trigger_data.improvement else {
        return Ok(EffectResult::Resolved);
    };
    if !improvements.contains(&built) {
        return Ok(EffectResult::Resolved);
    }
    // The context mirrors the canonical payment path
    // (`pay_for_card_play_with_cost_option`): the dispatch round, the
    // dispatcher's used-spaces snapshot and the owner's card counters, at
    // extra food 0 (the printed occupation-cost waiver).
    let play_context =
        crate::cards::CardPlayContext::with_worker_spaces(ctx.round, Some(ctx.used_spaces))
            .with_card_counters(ctx.card_accumulations.get(&ctx.card_owner));
    let player_ref: &crate::model::Player = ctx.player;
    let card_set: &CardSet = ctx.card_set;
    let can_play = ctx.cards.hands.get(ctx.card_owner).is_some_and(|hand| {
        hand.iter().any(|held| {
            card_set.definition(held).is_some_and(|card| {
                card.kind == crate::cards::CardKind::Occupation
                    && crate::cards::can_play_in_context(
                        card_set,
                        card,
                        player_ref,
                        play_context,
                        0,
                    )
            })
        })
    });
    if !can_play || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = PendingKind::AfterCraftImprovementPlayOccupation {
        source_card: card_id.to_owned(),
        plays_remaining: max_count,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "improvement": built.id(),
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

fn handle_after_room_build_discounted_improvement_action(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    discount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(previous) = &trigger_data.previous_player else {
        return Ok(EffectResult::Resolved);
    };
    let rooms_built = ctx.player.rooms().saturating_sub(previous.rooms());
    if rooms_built == 0 {
        return Ok(EffectResult::Resolved);
    }
    let options = crate::improvement_discount_ops::d096_improvement_options(
        ctx.card_set,
        ctx.player,
        ctx.cards
            .hands
            .get(ctx.card_owner)
            .map_or(&[][..], Vec::as_slice),
        ctx.improvement_market,
        ctx.round,
        discount,
    );
    if options.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let decision = crate::pending::PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::MajorOrMinorImprovementAction {
            source_card: card_id.to_owned(),
            options,
            trigger_space: Space::FarmExpansion,
            declinable: true,
        },
        String::new(),
        serde_json::json!({
            "card": card_id,
            "d096_discount": discount,
            "d096_remaining_offers": rooms_built.saturating_sub(1),
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}
