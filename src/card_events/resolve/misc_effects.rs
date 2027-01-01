//! Miscellaneous card effect resolution.
//! Extracted mechanically from `src/card_events/resolve.rs` (Issue #3409) with no behavior changes.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_misc_effects(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    _all_players: &[Player],
    route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        // B049 天秤: never fires via the generic phase scan;
        // dispatch_play's two after-play scans own it.
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
            EffectResult::Resolved
        }
        // B081 手引き車: applied by the dedicated pass in
        // `dispatch_work_phase_start_with_accumulations` (needs
        // `space_extra_goods`); the generic handler is intentionally a no-op.
        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => EffectResult::Resolved,
        CardEffect::Passive {
            rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
        } => {
            let points = special_food_points(ctx, card_id, trigger_data);
            if points > 0 {
                ctx.player.bonus_points = ctx
                    .player
                    .bonus_points
                    .checked_add(i32::try_from(points).map_err(|_| "bonus points overflow")?)
                    .ok_or("bonus points overflow")?;
                ctx.card_uses_game.insert(card_id.to_owned(), 1);
            }
            EffectResult::Resolved
        }
        CardEffect::Passive { rule } => handle_passive(ctx, player, card_id, rule)?,
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => EffectResult::Resolved,
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { food_cost } => {
            handle_after_animal_market_optional_buy_same_animal(
                ctx,
                card_id,
                *food_cost,
                trigger_data,
            )?
        }
        CardEffect::AfterAnimalAcquisitionBonusPoints {
            animal,
            threshold,
            points,
            food,
        } => handle_after_animal_acquisition_bonus_points(
            ctx, card_id, *animal, *threshold, *points, *food,
        )?,
        CardEffect::AfterImprovementGainPrintedCost => {
            handle_after_improvement_printed_cost_gain(ctx, player, trigger_data)?
        }
        CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood { .. } => {
            handle_after_improvement_pay_printed_cost_building_resource_for_food(
                ctx, player, trigger_data,
            )?
        }
        CardEffect::AfterClayConstructionGain { good, amount } => {
            handle_after_clay_construction_gain(ctx, player, good, *amount, trigger_data)?
        }
        CardEffect::EndGameBonus { .. } => {
            // Scoring is handled separately in evaluation; no runtime effect.
            EffectResult::Resolved
        }
        CardEffect::AllPlayerEndGameBonus { .. } => {
            // Scoring is handled separately in standings_with_cards; no
            // runtime effect.
            EffectResult::Resolved
        }
        // Preserve the existing chosen-order executor's no-op cases.
        CardEffect::PlaceClayOnUnusedFarmyard
        | CardEffect::AfterWorkerBonusPoints { .. }
        | CardEffect::OpenAirFarmer
            if route == ResolutionRoute::ChosenOrder =>
        {
            EffectResult::Resolved
        }
        CardEffect::PlaceClayOnUnusedFarmyard => handle_place_clay_on_unused_farmyard(ctx)?,
        CardEffect::FreePlayRoundOneLaborStart => {
            // E096 長老: the free round-1 labour-start play timing is not
            // expressible in the current action vocabulary; the card counts
            // as an occupation and has no further runtime effect.
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerBonusPoints { space, amount } => {
            handle_after_worker_bonus_points(ctx, *space, *amount, trigger_data)?
        }
        CardEffect::OpenAirFarmer => handle_open_air_farmer(ctx)?,
        CardEffect::PostPlayPassLeft => {
            // Zone move executed by the engine play arm, not here.
            EffectResult::Resolved
        }
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
            good,
            than,
            gain,
            amount,
        } => handle_after_work_phase_gain_if_resource_greater_than(ctx, good, than, gain, *amount)?,
        CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood {
            spaces,
            good,
            amount,
        } => handle_end_of_work_phase_gain_per_accumulation_space_with_good(
            ctx, spaces, good, *amount,
        )?,
        CardEffect::ReturningHomeGainIf { .. }
        | CardEffect::ReturningHomeCopyEffect { .. }
        | CardEffect::ReturningHomeRelocateArchwayWorker
        | CardEffect::ReturningHomeCurator
        | CardEffect::ReturningHomeStrawHatRelocateOrFood
        // A035 水泳教室: the per-newborn bonus is applied by the
        // returning-home phase machinery itself (returning_home.rs), so the
        // generic dispatcher treats it as already resolved.
        | CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. }
        // A029 ビールベンチ: the optional payment is scheduled and resolved by
        // the returning-home RoundEnd machinery, never by the generic
        // dispatcher.
        | CardEffect::ReturningHomeOptionalPayment { .. }
        | CardEffect::ReturningHomeOptionalFamilyGrowth { .. }
        | CardEffect::ReturningHomePaidFarmlandUse { .. }
        | CardEffect::ReturningHomeApiarySowOneField
        | CardEffect::ReturningHomeDiscardAllClayChoice { .. }
        | CardEffect::ReturningHomeReturnStableForMinorAction { .. }
        // D097 無心する学生: scheduled and executed by the AfterReturningHome
        // machinery, never by the generic dispatcher.
        | CardEffect::HarvestStartFreeOccupation
        // C092 秋の母: scheduled and executed by the AfterReturningHome
        // machinery, never by the generic dispatcher.
        | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
        // C097 種子研究者: both halves are owned by the returning-home
        // machinery (`returning_home::scheduled_gains` for the mandatory
        // 2 food and `seed_pair_free_occupation_effects` for the optional
        // fee-0 occupation play), never by the generic dispatcher.
        | CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied { .. }
        | CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone { .. } => EffectResult::Resolved,
        CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced { good, amount } => {
            handle_end_of_work_phase_gain_if_farmyard_good_placed(ctx, good, *amount)?
        }
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
            spaces,
            good,
            amount,
        } => handle_end_of_work_phase_gain_if_spaces_occupied(
            ctx,
            spaces,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied {
            spaces,
            min_round,
            gains,
        } => handle_end_of_work_phase_gain_if_spaces_unoccupied(
            ctx,
            spaces,
            *min_round,
            gains,
            trigger_data,
        )?,
        // E026 日時計: the printed 「種をまく」 offer is an optional player
        // choice. The work-phase-end dispatcher cannot pause (see
        // `dispatch_work_phase_end`), so the live offer is opened by the
        // work-phase-end boundary (`engine::pause_at_night_school` /
        // `resume_after_work_phase_rooms`) through `crate::e026_sundial`;
        // this scan arm stays a no-op so the same effect never opens twice.
        // The round gate (rounds 7 and 9 ONLY) is still enforced in
        // `conditions::farm_and_other_condition_holds`.
        CardEffect::WorkPhaseEndOfferSow { .. } => EffectResult::Resolved,
        CardEffect::SpecialBreed {
            grain,
            allow_field_grain,
        } => {
            if matches!(card_id, "A084" | "C084") {
                // Offered once per harvest-free round end through the
                // resumable returning-home queue (scheduled_round_end_effects).
                EffectResult::Resolved
            } else {
                handle_special_breed(ctx, *grain, *allow_field_grain, trigger_data)?
            }
        }
        // B053 彫刻学科: the optional exchange is offered by the resumable
        // round-end queue (`returning_home::scheduled_round_end_effects`),
        // so the non-pausing scan stays a no-op.
        CardEffect::NonHarvestRoundEndChooseExchange { .. } if card_id == "B053" => {
            EffectResult::Resolved
        }
        CardEffect::NonHarvestRoundEndChooseExchange { options } => {
            handle_non_harvest_round_end_choose_exchange(ctx, options, trigger_data)?
        }
        // D064 焼き菓子教室: the optional Bake Bread action is offered by
        // the resumable round-end queue (`returning_home::
        // scheduled_round_end_effects`), so the non-pausing scan stays a
        // no-op and never bakes on the owner's behalf.
        CardEffect::NonHarvestRoundEndBakeBread => EffectResult::Resolved,
        // A070 掘り取り機: the printed optional field choice is offered by
        // the resumable round-end queue (`returning_home::
        // scheduled_round_end_effects`), never by the non-pausing round-end
        // scan, so this arm is a no-op.
        CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => EffectResult::Resolved,
        CardEffect::NonHarvestRoundEndFoodDebt => {
            if ctx.player.supply.food > 0 {
                ctx.player.supply.pay(Good::Food, 1)?;
            } else {
                ctx.player.begging = ctx
                    .player
                    .begging
                    .checked_add(1)
                    .ok_or("begging marker overflow")?;
            }
            EffectResult::Resolved
        }
        // A058 アスパラガスナイフ: the printed optional returning-home field
        // choice is offered by the resumable round-end queue
        // (`returning_home::scheduled_round_end_effects`), so this scan arm
        // stays a no-op.
        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => EffectResult::Resolved,
        // B139 森林科学者: the condition scan (effect_condition_holds) already
        // gated the round-end site and the empty-board-wood check, so the
        // handler only picks the printed tier for the round and grants it.
        CardEffect::RoundEndGainIfBoardWoodEmpty {
            food_rounds_1_4,
            food_round_5_plus,
        } => handle_round_end_gain_if_board_wood_empty(ctx, *food_rounds_1_4, *food_round_5_plus)?,
        // D079 Carrot Museum: the condition scan (effect_condition_holds)
        // already gated the round-end site and the printed round set, so
        // the handler only reads the scaled field/supply counts.
        CardEffect::RoundEndGainFromVegetables { .. } => {
            handle_round_end_gain_from_vegetables(ctx)?
        }
        CardEffect::ReturningHomePlaceOnCard { good, amount } => {
            handle_returning_home_place_on_card(ctx, card_id, good, *amount)?
        }
        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
            handle_after_fireplace_upgrade_gain(ctx, *wood, *vegetable, trigger_data)?
        }
        CardEffect::EndGameScoreFromCard {
            good,
            exclude_counts,
            points_per,
        } => handle_end_game_score_from_card(
            ctx,
            player,
            card_id,
            good,
            exclude_counts,
            *points_per,
        )?,
        CardEffect::AfterCardPlayGainFromCard { .. } => EffectResult::Resolved,
        CardEffect::SpendResource {
            trigger: spec,
            options,
            optional,
        } => handle_spend_resource(ctx, card_id, spec, options, *optional, trigger_data)?,
        CardEffect::AfterAnyWorkerPlaceOnCard {
            good,
            amount,
            until_round,
        } => handle_after_any_worker_place_on_card(
            ctx,
            player,
            card_id,
            good,
            *amount,
            *until_round,
            trigger_data,
        )?,
        CardEffect::MajorImprovementFreeFromCard { food_amount } => {
            handle_major_improvement_free_from_card(
                ctx,
                player,
                card_id,
                *food_amount,
                trigger_data,
            )?
        }
        CardEffect::BeforeCookingImprovementMoveFromCard { max } => {
            handle_before_cooking_improvement_move_from_card(
                ctx,
                player,
                card_id,
                *max,
                trigger_data,
            )?
        }
        CardEffect::AfterAnyImprovementPlaceOnCard {
            good,
            amount,
            points_per,
        } => handle_after_any_improvement_place_on_card(
            ctx,
            player,
            card_id,
            good,
            *amount,
            *points_per,
            trigger_data,
        )?,
        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. } => {
            if let (EventKind::WorkerPlaced, Some(previous)) =
                (trigger_data.site, trigger_data.previous_player.as_ref())
            {
                ctx.player
                    .award_stable_build_round_good(previous, ctx.round, card_id, effect);
            }
            EffectResult::Resolved
        }
        // B027 工具箱 (Toolbox): the post-turn workshop build offer opens as
        // an optional decision (the B026/E015 decision-creation shape).
        CardEffect::AfterTurnBuildWorkshopGrant => {
            handle_after_turn_build_workshop_grant(ctx, card_id, trigger_data)?
        }
        // C048 農園 (Farmstead): the mandatory per-turn food grant when the
        // owner's turn used a previously unused farmyard space.
        CardEffect::AfterTurnUnusedFarmSpaceGain { good, amount } => {
            handle_after_turn_unused_farm_space_gain(ctx, card_id, good, *amount, trigger_data)?
        }
        // D027 再教育 (Retraining): the post-renovation-turn swap offer
        // opens as an optional decision (the B027 decision-creation shape).
        CardEffect::AfterTurnRetrainingSwapOffer => {
            handle_after_turn_retraining_swap_offer(ctx, card_id, trigger_data)?
        }
        // A048 削り馬 (Shaving Horse): mandatory exchange at 7+ wood, optional
        // decision at 5..=6 wood.
        CardEffect::AfterWoodDepositThresholdExchange => {
            handle_after_wood_deposit_threshold_exchange(ctx, card_id, trigger_data)?
        }
        // D074 Royal Wood: end-of-turn wood rebate (after-worker snapshot).
        CardEffect::AfterTurnWoodPaidRefund { spaces, .. } => {
            handle_after_turn_wood_paid_refund(ctx, card_id, trigger_data, spaces)?
        }
        CardEffect::AfterStableBuiltGainFood {
            amount,
            last_stable_amount,
        } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_s = prev.stables_committed() as u32;
                let post_s = ctx.player.stables_committed() as u32;
                let mut food = 0u32;
                for ord in (prev_s + 1)..=post_s {
                    food += if ord == 4 {
                        *last_stable_amount
                    } else {
                        *amount
                    };
                }
                if food > 0 {
                    grant_goods_and_points(ctx.player, &[(Good::Food, food)], 0)?;
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterTurnMultipleStablesGainAnimal { animal, amount, .. } => {
            let plan = auto_animal_plan(ctx.player, *animal, *amount);
            crate::engine::place_animals(ctx.player, &plan, *amount, &ctx.card_set.definitions)?;
            EffectResult::Resolved
        }
        CardEffect::AfterStableOrdinalGain {
            good_rewards,
            animal_rewards,
        } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_s = prev.stables_committed() as u32;
                let post_s = ctx.player.stables_committed() as u32;
                for ord in (prev_s + 1)..=post_s {
                    for &(o, good, amt) in good_rewards {
                        if o == ord && amt > 0 {
                            gain_good(ctx, good, amt)?;
                        }
                    }
                    for &(o, animal, amt) in animal_rewards {
                        if o == ord && amt > 0 {
                            let plan = auto_animal_plan(ctx.player, animal, amt);
                            crate::engine::place_animals(
                                ctx.player,
                                &plan,
                                amt,
                                &ctx.card_set.definitions,
                            )?;
                        }
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::CardActionSpace { .. } => {
            // Registration is an engine post-play hook with access to the
            // owner and public occupancy state. It is not an on-play reward.
            EffectResult::Resolved
        }
        CardEffect::HardCluster2Card { kind } => {
            crate::hard_cluster_2_ops::on_play(ctx.player, round_now, card_id, *kind)?;
            EffectResult::Resolved
        }
        CardEffect::OtherPlayerReactionCard { .. } => EffectResult::Resolved,
        // A142 is collected once across all seats by the worker dispatcher.
        // Resolving it here too would duplicate the owner's own Reed Bank take.
        CardEffect::OtherPlayerInterruptCard { .. } => EffectResult::Resolved,
        CardEffect::Anytime(_) => EffectResult::Resolved,
        CardEffect::SkipNextHarvest => {
            ctx.player.c108_next_harvest_skip.arm();
            EffectResult::Resolved
        }
        CardEffect::NextHarvestFamilyGrowthWithRoom => {
            // C024: arm only; the harvest route consumes the flag at the
            // start of the next harvest (see harvest_fields).
            ctx.player.c024_next_harvest_family_growth = true;
            EffectResult::Resolved
        }
        CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => EffectResult::Resolved,
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_misc_effects: {effect:?}"
            ))
        }
    })
}
