//! Harvest and sow card effect resolution.
//! Extracted mechanically from `src/card_events/resolve.rs` (Issue #3409) with no behavior changes.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_harvest_and_sow(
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
        CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => EffectResult::Resolved,
        CardEffect::AnimalHolding {
            kind,
            capacity,
            unused_food_yield,
        } => handle_animal_holding(ctx, player, card_id, kind, capacity, *unused_food_yield),
        CardEffect::HarvestBreedingOptionalBuy { .. } => EffectResult::Resolved,
        // B067's mandatory gain is applied directly by
        // `apply_before_bake_gains` on the engine path (the generic
        // dispatcher has no accumulation-owner snapshot here), so resolving
        // it as a no-op keeps direct dispatch harmless. D066's PR-shaped
        // exchange goes through the shared bake-bread exchange handler so
        // `dispatch_before_bake_bread` surfaces the same decision shape as
        // the main `BeforeBakeBreadOptionalExchange` variant.
        CardEffect::BeforeBakeGainPerAccumulationWorker { .. } => EffectResult::Resolved,
        CardEffect::BeforeBakeOptionalExchange {
            pay_good,
            pay_amount,
            gain_good,
            gain_amount,
        } => handle_bake_bread_optional_exchange(
            ctx,
            card_id,
            pay_good,
            *pay_amount,
            gain_good,
            *gain_amount,
            0,
            trigger_data,
        )?,
        CardEffect::AfterSowGain { good, amount } => {
            handle_after_sow_gain(ctx, player, good, *amount, trigger_data)?
        }
        CardEffect::AfterSowGainPerDistinctCrop { amount }
        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount } => {
            handle_after_sow_gain_per_distinct_crop(ctx, player, *amount, trigger_data)?
        }
        CardEffect::HarvestFieldGainIfNoMinorPlayed { good, amount } => {
            handle_gain_if_no_minor_played(ctx, player, good, *amount)?
        }
        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast {
            threshold,
            good,
            amount,
        } => handle_harvest_field_gain_if_grain_harvested_at_least(
            ctx, player, *threshold, good, *amount,
        )?,
        CardEffect::AfterHarvestBakeGain { amount } => {
            handle_after_harvest_bake_gain(ctx, player, *amount, trigger_data)?
        }
        CardEffect::BeforeBakeBreadOptionalExchange {
            give,
            give_amount,
            receive,
            receive_amount,
            bonus_points,
        }
        | CardEffect::AfterBakeBreadOptionalExchange {
            give,
            give_amount,
            receive,
            receive_amount,
            bonus_points,
        } => handle_bake_bread_optional_exchange(
            ctx,
            card_id,
            give,
            *give_amount,
            receive,
            *receive_amount,
            *bonus_points,
            trigger_data,
        )?,
        CardEffect::HarvestFieldGain { rule, good, amount } => {
            handle_harvest_field_gain(ctx, player, rule, good, *amount, trigger_data)?
        }
        CardEffect::HarvestFieldGainPointsIfFarmyardFull {
            points_per_vegetable,
        } => handle_harvest_field_points_if_farmyard_full(
            ctx,
            player,
            *points_per_vegetable,
            trigger_data,
        )?,
        CardEffect::AfterHarvestGain { good, amount } => {
            handle_after_harvest_gain(ctx, player, good, *amount)?
        }
        CardEffect::AfterHarvestGainIfAtLeast {
            good,
            threshold,
            gain,
            amount,
        } => handle_after_harvest_gain_if_at_least(ctx, player, good, *threshold, gain, *amount)?,
        CardEffect::AfterHarvestGainPointsIfHouse { house, points } => {
            handle_after_harvest_gain_points_if_house(ctx, house, *points)?
        }
        CardEffect::AfterHarvestChooseGainIfAtLeast {
            good,
            threshold,
            gain,
            amount,
            upgrade_threshold,
            upgrade_gain,
            upgrade_amount,
        } => handle_after_harvest_choose_gain_if_at_least(
            ctx,
            player,
            good,
            *threshold,
            gain,
            *amount,
            *upgrade_threshold,
            upgrade_gain,
            *upgrade_amount,
            trigger_data,
        )?,
        CardEffect::AfterHarvestOptionalExchange {
            cost,
            cost_amount,
            gain,
            gain_amount,
        } => {
            if card_id == "C113" {
                // The printed purchase is optional and offered by the resumable
                // harvest window (PostHarvestPurchase), not by this tail scan.
                EffectResult::Resolved
            } else {
                handle_after_harvest_optional_exchange(ctx, cost, *cost_amount, gain, *gain_amount)?
            }
        }
        // B082 is offered by the resumable harvest window, never by the tail scan.
        CardEffect::AfterHarvestOptionalPurchase => EffectResult::Resolved,
        CardEffect::HarvestFieldOptionalExchange {
            cost,
            cost_amount,
            gain,
            gain_amount,
        } => handle_harvest_field_optional_exchange(
            ctx,
            player,
            cost,
            *cost_amount,
            gain,
            *gain_amount,
        )?,
        CardEffect::HarvestStartGainIfFields {
            crop,
            threshold,
            good,
            amount,
        } => handle_harvest_start_gain_if_fields(
            ctx,
            player,
            crop,
            *threshold,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex => {
            crate::card_events::harvest::handle_harvest_start_gain_bonus_point_if_grain_fields_at_least_harvest_index(ctx)?
        }
        CardEffect::HarvestStartGain { good, amount } => {
            handle_harvest_start_gain(ctx, good, *amount)?
        }
        CardEffect::HarvestStartGainAnimalByFencedStables => {
            let fenced_stables = ctx
                .player
                .pastures
                .iter()
                .flat_map(|pa| pa.cells.iter())
                .filter(|&&c| ctx.player.farm[c].stable)
                .count();
            let animal = match fenced_stables {
                0 => None,
                1 => Some(Animal::Sheep),
                2 => Some(Animal::Boar),
                _ => Some(Animal::Cattle),
            };
            if let Some(animal) = animal {
                let plan = crate::card_events::auto_animal_plan(ctx.player, animal, 1);
                let _ =
                    crate::engine::place_animals(ctx.player, &plan, 1, &ctx.card_set.definitions);
            }
            EffectResult::Resolved
        }
        CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. } => EffectResult::Resolved,
        // Dormant: harvest-feeding effects are executed by the engine's
        // harvest step (harvest.rs), not via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingGainIfHouse { .. }
        | CardEffect::HarvestFeedingEndGainIfNoFood { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. }
        | CardEffect::HarvestFeedingBakeBread
        // E085 皮なめし職人 (Master Tanner): convert animal to food and check
        // card becomes room are executed by the engine's harvest step.
        | CardEffect::ConvertAnimalToFoodBoar
        | CardEffect::ConvertAnimalToFoodCattle
        | CardEffect::CheckCardBecomesRoom
        // E142 密輸業者 (Smuggler): harvest feeding exchange executed by
        // the engine's harvest step.
        | CardEffect::HarvestFeedingExchange => EffectResult::Resolved,
        // Dormant: E083 牧人の笛 is executed directly by the engine's
        // harvest step, not via the phase scan.
        CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. } => {
            EffectResult::Resolved
        }
        // B-band ch01 remaining effects (B054/B117/B160)
        CardEffect::AfterSowGainPerStable { good, amount } => {
            handle_after_sow_gain_per_stable(ctx, good, *amount)?
        }
        CardEffect::AfterSowGainPerVegetableField { good, amount } => {
            handle_after_sow_gain_per_vegetable_field(ctx, good, *amount)?
        }
        // A079 園芸用くわ / C073 海藻肥料 (after_sow, `sow_unconditional`)
        CardEffect::AfterSowGainIfVegetableSown { gains } => {
            handle_after_sow_gain_if_vegetable_sown(ctx, gains)?
        }
        CardEffect::AfterSowGainWithRoundAlternative {
            primary_good,
            primary_amount,
            alternate_good,
            alternate_amount,
            alternate_from_round,
        } => handle_after_sow_gain_with_round_alternative(
            ctx,
            primary_good,
            *primary_amount,
            alternate_good,
            *alternate_amount,
            *alternate_from_round,
        )?,
        // E071/E079: the after-sow handlers read the rich `SowPayload`
        // recorded on the player by the after-sow dispatcher.
        CardEffect::AfterSowGainIfSownAtLeast {
            good,
            amount,
            min_fields,
        } => handle_after_sow_gain_if_sown_at_least(ctx, good, *amount, *min_fields)?,
        CardEffect::AfterSowExtraCropOnPastureAdjacent { amount } => {
            handle_after_sow_extra_crop_on_pasture_adjacent(ctx, *amount)?
        }
        CardEffect::FeedingPhaseGainFromCard { good } => {
            handle_feeding_phase_gain_from_card(ctx, player, card_id, good)?
        }
        CardEffect::AfterHarvestPlaceOnCard {
            good,
            amount,
            optional,
        } => handle_after_harvest_place_on_card(ctx, player, card_id, good, *amount, *optional)?,
        CardEffect::FeedingPhaseGainPerCardCounter { from, to } => {
            handle_feeding_phase_gain_per_card_counter(ctx, player, card_id, from, to)?
        }
        CardEffect::PlowField {
            trigger,
            amount,
            optional,
            once_per_game,
            cost,
        } => handle_plow_field(
            ctx,
            card_id,
            trigger,
            *amount,
            *optional,
            *once_per_game,
            *cost,
            trigger_data,
        )?,
        CardEffect::HarvestFieldOptionalAddCrop { .. }
        | CardEffect::HarvestFieldBonusExchange { .. }
        | CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. }
        | CardEffect::EndScoringGainVegetablesByCardSets => EffectResult::Resolved,
        CardEffect::SowYieldDelta { delta } => {
            ctx.player.sow_yield_delta += *delta;
            EffectResult::Resolved
        }
        CardEffect::ReplantLastCropAfterHarvest | CardEffect::StableFertilizerExtraHarvest => {
            EffectResult::Resolved
        }
        CardEffect::HarvestFinalBonusExchange { .. } => {
            if !(1..=14).contains(&ctx.round) {
                return Err("final bonus exchange requires a real play round".into());
            }
            crate::bonus_scoring_ops::record_card_play_round(ctx.player, card_id, ctx.round);
            EffectResult::Resolved
        }
        CardEffect::HarvestStartBuyAnimalPerPasture { .. } => EffectResult::Resolved,
        CardEffect::HarvestStartBasketCarrierPurchase { .. } => EffectResult::Resolved,
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_harvest_and_sow: {effect:?}"
            ))
        }
    })
}
