//! After-worker card effect resolution.
//! Extracted mechanically from `src/card_events/resolve.rs` (Issue #3409) with no behavior changes.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_after_worker(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // E131 needs the acting owner's own history, not the round-global set.
    // Other after-worker handlers do not consume this snapshot field.
    let owner_used_spaces = all_players
        .get(ctx.card_owner)
        .map(|owner| &owner.work_phase_used_spaces);
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        CardEffect::AfterWorkerSpaceAddUnderCrop => {
            let placed = ctx
                .player
                .under_crop_overlay
                .apply_a113_on_lesson(&ctx.player.farm);
            // Each returned cell is an actual new vegetable placed beneath
            // standing grain on a physical farm field. The occupied-field
            // count at ordinary work commit cannot see a second crop layer.
            ctx.player.work_phase_farmyard_goods_placed = ctx
                .player
                .work_phase_farmyard_goods_placed
                .saturating_add(placed.len() as u32);
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainIfRevealedInRounds {
            rounds,
            good,
            amount,
        } => handle_after_worker_gain_if_reveal(ctx, good, *amount, rounds, trigger_data)?,
        CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { good, amount } => {
            handle_after_worker_gain_if_pre_harvest_revealed(ctx, good, *amount, trigger_data)?
        }
        CardEffect::AfterWorkerRoundGatedGain { rule } => {
            let grant = rule
                .selected_gain(rule.trigger_space, round_now, trigger_data.worker_gain)
                .ok_or("no matching worker gain for this round")?;
            gain_good(ctx, grant.good, grant.amount)?
        }
        CardEffect::AfterWorkerChoiceGain { space, options } => {
            handle_after_worker_choice_gain(ctx, space, options, trigger_data)?
        }
        CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        } => handle_after_worker_gain(ctx, player, space, good, *amount, trigger_data)?,
        CardEffect::AfterWorkerGainBundle { goods, .. } => {
            crate::cards::gain_worker_goods(ctx.player, goods)?;
            let grain = goods
                .iter()
                .filter(|(good, _)| *good == Good::Grain)
                .map(|(_, amount)| *amount)
                .sum();
            settle_grain_receipt(
                ctx.player,
                ctx.card_accumulations,
                ctx.card_uses_game,
                ctx.round,
                grain,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainIfUsed {
            space,
            required_space,
            good,
            amount,
        } => handle_after_worker_gain_if_used(
            ctx,
            player,
            space,
            required_space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { good, amount } => {
            handle_after_worker_gain_same_good_accumulation(ctx, good, *amount, trigger_data)?
        }
        CardEffect::AfterWorkerGainPerNewAnimal {
            spaces,
            animal,
            good,
            amount,
        } => {
            if trigger_data.site == EventKind::WorkerPlaced
                && trigger_data.space.is_some_and(|s| spaces.contains(&s))
            {
                if let Some(prev) = trigger_data.previous_player.as_ref() {
                    let gained = ctx
                        .player
                        .animal_count(*animal)
                        .saturating_sub(prev.animal_count(*animal));
                    if gained > 0 {
                        let total = gained.saturating_mul(*amount);
                        let cur = ctx.player.supply.get(*good);
                        ctx.player.supply.set(*good, cur.saturating_add(total));
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
            space,
            inspected_space,
            min_accumulated,
            max_accumulated,
            good,
            amount,
        } => {
            if trigger_data.site == EventKind::WorkerPlaced && trigger_data.space == Some(*space) {
                if let Some(accums) = ctx.accumulations.as_deref() {
                    let count = accums.get(inspected_space).copied().unwrap_or(0);
                    let min_ok = min_accumulated.is_none_or(|m| count >= m);
                    let max_ok = max_accumulated.is_none_or(|m| count <= m);
                    if min_ok && max_ok {
                        let cur = ctx.player.supply.get(*good);
                        ctx.player.supply.set(*good, cur.saturating_add(*amount));
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, good } => {
            handle_after_worker_gain_other_accumulation_food(
                ctx,
                player,
                space,
                good,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerOptionalTakeOtherAccumulation {
            sheep_market,
            reed_bank,
        } => handle_after_worker_optional_take_other_accumulation(
            ctx,
            card_id,
            sheep_market,
            reed_bank,
            trigger_data,
        )?,
        // A082 労働証明書: after any action-space use, optionally take one
        // building resource from a 4+ building-resource accumulation space.
        CardEffect::AfterWorkerOptionalTakeBuildingResource {
            min_building_resources,
        } => handle_after_worker_optional_take_building_resource(
            ctx,
            card_id,
            *min_building_resources,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalBundleGain {
            space,
            owner_goods,
            others_good,
            others_amount,
        } => handle_after_worker_optional_bundle_gain(
            ctx,
            player,
            card_id,
            space,
            owner_goods,
            others_good,
            *others_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainAnimal {
            space,
            animal,
            amount,
        } => handle_after_worker_gain_animal(ctx, space, animal, *amount, trigger_data)?,
        CardEffect::AfterWorkerSpendPlowField {
            space,
            good,
            amount,
            plow,
        } => handle_after_worker_spend_plow_field(ctx, space, good, *amount, *plow, trigger_data)?,
        // A164 柴刈り: after using a wood accumulation space, optionally pay
        // wood for an animal; the paid wood returns to the space at resolution.
        CardEffect::AfterWorkerSpendAnimalExchange {
            space,
            give,
            give_amount,
            animal,
            animal_amount,
        } => handle_after_worker_spend_animal_exchange(
            ctx,
            card_id,
            space,
            give,
            *give_amount,
            animal,
            *animal_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerScheduleFood { space, rounds } => {
            handle_after_worker_schedule_food(ctx, space, *rounds, trigger_data)?
        }
        CardEffect::AfterWorkerOptionalBuyBuildingResource {
            spaces,
            wood_clay_reed_food_cost,
            stone_food_cost,
        } => handle_after_worker_optional_buy_building_resource(
            ctx,
            card_id,
            spaces,
            *wood_clay_reed_food_cost,
            *stone_food_cost,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty {
            min_round,
            bonus_point_delta,
        } => handle_after_worker_optional_family_growth_for_penalty(
            ctx,
            card_id,
            *min_round,
            *bonus_point_delta,
        )?,
        CardEffect::AfterWorkerOptionalBuySpecificAnimal {
            space,
            animal,
            food_cost,
        } => {
            let options = worker::fixed_animal_purchase_options(
                ctx.player,
                *animal,
                *food_cost,
                ctx.card_set,
            );
            if trigger_data.space != Some(*space) || options.is_empty() {
                EffectResult::Resolved
            } else {
                let payload = serde_json::json!({
                    "type": "b166_cattle_purchase", "cost": food_cost, "options": options,
                });
                let kind = PendingKind::Custom {
                    source_card: card_id.to_owned(),
                    payload: payload.clone(),
                };
                EffectResult::Pending(Box::new(PendingDecision::new(
                    0,
                    ctx.card_owner,
                    kind,
                    String::new(),
                    payload,
                )))
            }
        }
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable {
            space,
            sheep_food,
            boar_food,
            cattle_food,
        } => handle_after_worker_optional_buy_animal_from_table(
            ctx,
            card_id,
            space,
            *sheep_food,
            *boar_food,
            *cattle_food,
            trigger_data,
        )?,
        CardEffect::AfterWorkerDayLaborerChoice {
            sheep_amount,
            grain_amount,
            boar_food,
            cattle_food,
        } => handle_after_worker_day_laborer_choice(
            ctx,
            card_id,
            *sheep_amount,
            *grain_amount,
            *boar_food,
            *cattle_food,
            trigger_data,
        )?,
        // B087 日雇い農夫: build 1 room or renovate after Day Laborer.
        CardEffect::AfterWorkerDayLaborerBuildOrRenovate { max_rooms } => {
            handle_after_worker_day_laborer_build_or_renovate(
                ctx,
                card_id,
                *max_rooms,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerGainPerAnimal { space, good, per } => {
            handle_after_worker_gain_per_animal(ctx, space, good, *per, trigger_data)?
        }
        CardEffect::AfterWorkerPayToScheduleFood {
            space,
            pay_good,
            pay_amount,
            rounds,
        } => handle_after_worker_pay_to_schedule_food(
            ctx,
            space,
            pay_good,
            *pay_amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalExchange {
            space,
            give,
            give_amount,
            receive,
            receive_amount,
        } => handle_after_worker_optional_exchange(
            ctx,
            card_id,
            space,
            give,
            *give_amount,
            receive,
            *receive_amount,
            trigger_data,
        )?,
        // B147 緑衣の狩人
        CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
            space,
            pay_good,
            pay_amount,
            animal,
            amount,
        } => handle_after_worker_optional_pay_good_gain_animal(
            ctx,
            card_id,
            space,
            pay_good,
            *pay_amount,
            animal,
            *amount,
            trigger_data,
        )?,
        // C154 双子の研究者: optional pay-1-food-for-1-point offer once a
        // same-good accumulation sibling held an equal count before this
        // use's take.
        CardEffect::AfterWorkerAccumulationPairBuyPoints { cost, points } => {
            handle_after_worker_accumulation_pair_buy_points(
                ctx,
                card_id,
                *cost,
                *points,
                trigger_data,
            )?
        }
        // C168 動物捕り
        CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals {
            space,
            replaced_food,
            animals,
            food_per_remaining_harvest,
        } => handle_after_worker_day_laborer_replace_food_with_animals(
            ctx,
            card_id,
            space,
            *replaced_food,
            animals,
            *food_per_remaining_harvest,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalMultiExchange {
            space,
            give,
            give_amount,
            gains,
        } => handle_after_worker_optional_multi_exchange(
            ctx,
            space,
            give,
            *give_amount,
            gains,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
            space,
            give,
            give_amount,
            food_per_person,
            bonus_good,
            bonus_amount,
        } => handle_after_worker_optional_pay_for_food_per_person_and_good(
            ctx,
            space,
            give,
            *give_amount,
            *food_per_person,
            bonus_good,
            *bonus_amount,
            trigger_data,
        )?,
        // A015 大工の手斧
        CardEffect::AfterWorkerSpaceBuildStable {
            spaces,
            min_wood,
            wood_cost,
        } => handle_after_worker_space_build_stable(
            ctx,
            spaces,
            *min_wood,
            *wood_cost,
            trigger_data,
        )?,
        // C090/C091/D090 (PR #809): optional extra plow on repeated use.
        CardEffect::AfterWorkerSpaceOptionalPlow {
            spaces,
            amount,
            cost,
            first_person_only,
        } => handle_after_worker_space_optional_plow(
            ctx,
            card_id,
            spaces,
            *amount,
            *cost,
            *first_person_only,
            trigger_data,
        )?,
        // D112 若い農夫 (PR #809): grant a sow action on Major Improvement use.
        CardEffect::AfterWorkerSpaceGrantSowOnSpace { space } => {
            handle_after_worker_space_grant_sow_on_space(ctx, *space, trigger_data)?
        }
        // B128 配管工: grant an optional renovation that costs 2 fewer
        // building resources after the printed space is used.
        CardEffect::AfterWorkerSpaceGrantRenovation { space, discount } => {
            handle_after_worker_space_grant_renovation(
                ctx,
                card_id,
                *space,
                *discount,
                trigger_data,
            )?
        }
        // A018 車輪鋤
        CardEffect::AfterWorkerSpacePlowFields { spaces, amount } => {
            handle_after_worker_space_plow_fields(ctx, spaces, *amount, trigger_data)?
        }
        // A021 家族向け住宅
        CardEffect::AfterWorkerSpaceFamilyGrowth { space, food_amount } => {
            handle_after_worker_space_family_growth(ctx, space, *food_amount, trigger_data)?
        }
        // A023 採石事業所
        CardEffect::AfterWorkerSpaceImprovementAction {
            spaces,
            must_spend_stone,
        } => handle_after_worker_space_improvement_action(
            ctx,
            spaces,
            *must_spend_stone,
            trigger_data,
        )?,
        // A024 脱穀板
        CardEffect::AfterWorkerSpaceBakeBread { spaces } => {
            handle_after_worker_space_bake_bread(ctx, card_id, spaces, trigger_data)?
        }
        // C025 Steam Machine: the last-worker + accumulation gate lives in
        // the condition scan; the executor is the shared Bake Bread grant.
        // The engine-stamped `worker_is_last` context proof written here is
        // what `registered_legacy_bake_pending` later binds the canonical
        // Web route (and its pre-harvest preview) to this card.
        CardEffect::AfterLastAccumulationSpaceBakeBread => {
            let Some(space) = trigger_data.space else {
                return Ok(EffectResult::Resolved);
            };
            if trigger_data.event_kind != EventKind::WorkerPlaced
                || !trigger_data.worker_is_last
                || !space.is_accumulation_space(player_count, true)
            {
                return Ok(EffectResult::Resolved);
            }
            if !crate::card_events::c025_has_before_bake_enabler_with_market(
                ctx.card_set,
                ctx.player,
                ctx.improvement_market,
                1,
            ) {
                return Ok(EffectResult::Resolved);
            }
            if let Some(before) = crate::card_events::c025_next_before_bake_offer(
                ctx.card_set,
                ctx.card_owner,
                ctx.player,
                ctx.improvement_market,
                space,
                false,
                ctx.event_budget,
                ctx.card_uses,
                ctx.card_use_limits,
                0,
                0,
                false,
            )? {
                EffectResult::Pending(Box::new(before))
            } else {
                let b067_bonus = ctx.player.played_cards.iter().any(|id| {
                    ctx.card_set.definition(id).is_some_and(|card| {
                        card.effects.iter().any(|eff| {
                            matches!(
                                eff,
                                CardEffect::BeforeBakeGainPerAccumulationWorker {
                                    good: Good::Grain,
                                    amount,
                                } if *amount > 0
                            )
                        })
                    })
                });
                if crate::baking_capability::owned_baking_count(ctx.card_set, ctx.player) == 0
                    || (ctx.player.supply.grain == 0 && !b067_bonus)
                {
                    return Ok(EffectResult::Resolved);
                }
                let decision = PendingDecision::new(
                    0,
                    ctx.card_owner,
                    crate::pending::PendingKind::GrantedAction {
                        source_card: card_id.to_owned(),
                        action: crate::turn_flow_ops::GrantedActionKind::BakeBread,
                        trigger_space: space,
                        optional: true,
                    },
                    String::new(),
                    serde_json::json!({
                        "card": card_id,
                        "space": space,
                        "worker_is_last": trigger_data.worker_is_last,
                        "c025_must_bake": false,
                    }),
                );
                EffectResult::Pending(Box::new(decision))
            }
        }
        // A072 石灰肥料: one extra of each planted field's own crop per
        // Quarry accumulation-space use.
        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { spaces } => {
            handle_after_worker_space_add_crop_to_single_crop_type_fields(
                ctx,
                spaces,
                trigger_data,
            )?
        }
        // A095 釣り師
        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { space, max_food } => {
            handle_after_worker_accumulation_at_most_grant_improvement_action(
                ctx,
                *space,
                *max_food,
                trigger_data,
            )?
        }
        // E141 野菜販売人
        CardEffect::AfterWorkerSpaceOptionalImprovementAction { spaces } => {
            handle_after_worker_space_optional_improvement_action(
                ctx,
                card_id,
                spaces,
                trigger_data,
            )?
        }
        // C096 商人
        CardEffect::AfterWorkerSpacePayFoodRepeatImprovementAction { spaces, food_cost } => {
            handle_after_worker_space_pay_food_repeat_improvement_action(
                ctx,
                card_id,
                spaces,
                *food_cost,
                trigger_data,
            )?
        }
        // A115 森林官
        CardEffect::AfterWorkerSpaceSowOneField { spaces } => {
            handle_after_worker_space_sow_one_field(ctx, spaces, trigger_data)?
        }
        // E115 種の下僕
        CardEffect::GrantActionAfterSpace {
            spaces,
            action,
            optional,
        } => {
            handle_grant_action_after_space(ctx, card_id, spaces, *action, *optional, trigger_data)?
        }
        // A073 農業用肥料: grant one extra Sow action when the single
        // action converted enough previously-unused farmyard spaces.
        CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { min_spaces } => {
            handle_a073_sow_grant_if_farmyard_spaces_converted(
                ctx,
                card_id,
                *min_spaces,
                trigger_data,
            )?
        }
        // E015 釘入れかご
        CardEffect::AfterWorkerSpacePlaceStoneBuildFences { spaces } => {
            handle_after_worker_space_place_stone_build_fences(ctx, card_id, spaces, trigger_data)?
        }
        // B015 工作台
        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
            spaces,
            free_fence_segments,
        } => handle_after_worker_space_build_pasture_from_gained_wood(
            ctx,
            card_id,
            spaces,
            *free_fence_segments,
            trigger_data,
        )?,
        // B026 耕地の垣根
        CardEffect::AfterWorkerSpaceBuildFencesReplacement { space } => {
            handle_after_worker_space_build_fences_replacement(ctx, card_id, *space, trigger_data)?
        }
        // B028 林学教育
        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces } => {
            handle_after_worker_space_place_wood_play_occupation(
                ctx,
                card_id,
                spaces,
                trigger_data,
                owner_used_spaces,
            )?
        }
        // A149 塗装美術家: grant the discounted extra Build Rooms action.
        CardEffect::AfterWorkerSpaceBuildRooms {
            space,
            reed_discount_per_room,
        } => handle_after_worker_space_build_rooms(
            ctx,
            space,
            *reed_discount_per_room,
            trigger_data,
        )?,
        // A066 餌皿: 市場使用後に同種の家畜を既に保有していれば grain 1
        CardEffect::AfterWorkerGainIfOwnsAnimal {
            space,
            animal,
            good,
            amount,
        } => handle_after_worker_gain_if_owns_animal(
            ctx,
            player,
            space,
            animal,
            good,
            *amount,
            trigger_data,
        )?,
        // A107 待ち構え / A163 熟練建築家: worker-ordinal tier on an
        // accumulation space.
        CardEffect::AfterWorkerOrdinalAccumulationGain { matcher, tiers } => {
            handle_after_worker_ordinal_accumulation_gain(ctx, matcher, tiers, trigger_data)?
        }
        // A146/B162/D140/D143/D146/E055: pre-placement accumulation
        // count tiers.
        CardEffect::AfterWorkerAccumulationCountGain {
            matcher,
            mode,
            tiers,
            bonus_same_good,
        } => handle_after_worker_accumulation_count_gain(
            ctx,
            matcher,
            *mode,
            tiers,
            *bonus_same_good,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => {
            if let Some(tier) = trigger_data
                .space
                .zip(ctx.previous_accumulations)
                .and_then(|(space, prior)| tiers.iter().find(|tier| tier.matches(space, prior)))
            {
                grant_goods(ctx, &[(tier.reward_good, tier.reward_amount)])?;
            }
            EffectResult::Resolved
        }
        // B161 軟弱者: unused >= min accumulation exists.
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { min, gains } => {
            handle_after_worker_unused_accumulation_at_least_gain(ctx, *min, gains, trigger_data)?
        }
        // D165 猪追い: resolved in engine.rs using BoardLayout::revised_2016 + used_by_player.
        // C081 資源拠点: resolved by the engine's dedicated after-worker scan
        // (`dispatch_after_any_take_card_stacks`); the generic after-worker
        // resolver only no-ops it.
        // D150 信仰深い配偶者: resolved by the engine's inline post-work hook
        // in `apply_post_work_card_effects`, so the generic resolver no-ops it.
        CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
        | CardEffect::AfterAnyTakeGainFromCardStack { .. }
        | CardEffect::AfterWorkerOptionalReturnPlacedPersonHome { .. }
        | CardEffect::AdoptNewbornPayToActSameRound { .. }
        | CardEffect::ReturnFirstPersonOnSecondFamilyGrowth
        | CardEffect::AfterAnyTakeAccumulationCountGain { .. } => EffectResult::Resolved,
        // D164 ペット育成人: market use with an empty home afterwards.
        CardEffect::AfterWorkerGainAnimalIfHomeEmpty {
            space,
            animal,
            amount,
        } => handle_after_worker_gain_animal_if_home_empty(
            ctx,
            space,
            *animal,
            *amount,
            trigger_data,
        )?,
        // C058 木彫: wood-space use with own wood stock at most N.
        CardEffect::AfterWorkerGainIfStockAtMost {
            matcher,
            good,
            max,
            gains,
        } => handle_after_worker_gain_if_stock_at_most(
            ctx,
            matcher,
            *good,
            *max,
            gains,
            trigger_data,
        )?,
        // E059 刃付き櫛: food per animal standing on the sheep market.
        CardEffect::AfterWorkerGainPerMarketAnimal {
            space,
            market,
            good,
            amount,
            cap,
        } => handle_after_worker_gain_per_market_animal(
            ctx,
            space,
            market,
            *good,
            *amount,
            *cap,
            trigger_data,
        )?,
        // E067 穀物袋: grain per owned baking improvement.
        CardEffect::AfterWorkerGainPerBakingImprovement {
            space,
            good,
            amount,
        } => handle_after_worker_gain_per_baking_improvement(
            ctx,
            space,
            *good,
            *amount,
            trigger_data,
        )?,
        // A068 アスパラガスの贈り物: the fence-count condition needs the
        // round and the number of fences built by this action, both
        // available here through the pre-action snapshot.
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { good, amount, .. } => {
            handle_after_worker_gain_if_fences_at_least_round(ctx, good, *amount, trigger_data)?
        }
        // A052 手投げ斧: Forest/Copse/Grove use + pig_market accumulation
        // >= min -> gain.
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
            space,
            accumulation,
            min,
            good,
            amount,
        } => handle_after_worker_gain_if_animal_accumulation_at_least(
            ctx,
            player,
            space,
            accumulation,
            *min,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
            spaces,
            targets,
            payloads,
        } => handle_after_worker_space_place_on_round_spaces(
            ctx,
            card_id,
            spaces,
            targets,
            payloads,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainInRounds {
            spaces,
            rounds,
            goods,
            points,
        } => handle_after_worker_gain_in_rounds(ctx, spaces, rounds, goods, *points, trigger_data)?,
        CardEffect::AfterWorkerPlaceOnCard {
            space,
            good,
            amount,
        } => handle_after_worker_place_on_card(
            ctx,
            player,
            card_id,
            *space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainFromCard {
            space,
            good,
            amount,
        } => handle_after_worker_gain_from_card(
            ctx,
            player,
            card_id,
            *space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPlowExtraFromCard { space, max } => {
            handle_after_worker_plow_extra_from_card(
                ctx,
                player,
                card_id,
                *space,
                *max,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. } => {
            let animal = match ctx.player.house {
                House::Wood => Animal::Sheep,
                House::Clay => Animal::Boar,
                House::Stone => Animal::Cattle,
            };
            let plan = auto_animal_plan(ctx.player, animal, 1);
            let kind = crate::pending::PendingKind::ChooseAnimalPlacement {
                source_card: card_id.to_string(),
                animal,
                amount: 1,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "auto_plan": plan }),
            );
            return Ok(EffectResult::Pending(Box::new(decision)));
        }
        // E140 荷馬車の運転手: food per building resource taken from a
        // building-resource accumulation space, one round only. Both the
        // phase-scan and chosen-order routes reach this single arm, so the
        // >=2-triggerable fallback path behaves identically.
        CardEffect::AfterWorkerGainPerBuildingResourceTaken {
            amount_per_resource,
        } => handle_after_worker_gain_per_building_resource_taken(
            ctx,
            *amount_per_resource,
            card_id,
            trigger_data,
            round_now,
        )?,
        // B146 イリュージョニスト: the printed "may discard 1 hand card"
        // cost is the owner's choice, so an owner with a hand card to discard
        // gets the optional offer (headless paths resolve it with the
        // auto-confirm default in `headless_default_resolution`).
        CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount } => {
            match discard_for_building_resource_offer(ctx, trigger_data) {
                Some((good, hand)) => {
                    let decision = PendingDecision::new(
                        0,
                        ctx.card_owner,
                        crate::pending::PendingKind::Custom {
                            source_card: card_id.to_owned(),
                            payload: serde_json::json!({
                                "type": "after_worker_optional",
                                "card": card_id,
                                "space": trigger_data.space,
                                "action": "discard_for_building_resource",
                                "good": good,
                                "amount": amount,
                                "hand": hand,
                            }),
                        },
                        String::new(),
                        serde_json::json!({}),
                    );
                    EffectResult::Pending(Box::new(decision))
                }
                None => EffectResult::Resolved,
            }
        }
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_after_worker: {effect:?}"
            ))
        }
    })
}
