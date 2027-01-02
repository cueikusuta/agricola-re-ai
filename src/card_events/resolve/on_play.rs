//! On-play card effect resolution.
//! Extracted mechanically from `src/card_events/resolve.rs` (Issue #3409) with no behavior changes.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_on_play(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        CardEffect::OnPlayPlowUpTo { maximum, sites } => {
            let sites = sites
                .as_deref()
                .ok_or("choose the fields to plow, or decline")?;
            if sites.len() > usize::from(*maximum) {
                return Err("too many fields chosen".into());
            }
            for &site in sites {
                crate::engine::plow_at(ctx.player, site, true)?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayGain { good, amount } => handle_on_play_gain(ctx, player, good, *amount)?,
        CardEffect::OnPlayGainBegging { amount } => handle_on_play_gain_begging(ctx, *amount)?,
        CardEffect::OnPlayBakeBread => EffectResult::Resolved,
        // A027 窯置き場: the granted fixed-cost build from the improvement
        // market; no market entry / unpayable cost is a clean no-op.
        CardEffect::OnPlayBuildMajorImprovement { options, cost } => {
            handle_on_play_build_major_improvement(ctx, card_id, options, cost, trigger_data.space)?
        }
        CardEffect::OnPlayGainChoice { options } => {
            if ctx.pause_permitted && options.len() > 1 {
                let kind = crate::pending::PendingKind::ChooseGain {
                    source_card: card_id.to_owned(),
                    options: options
                        .iter()
                        .map(|(good, amount)| crate::pending::GainOption {
                            good: *good,
                            amount: *amount,
                        })
                        .collect(),
                };
                EffectResult::Pending(Box::new(PendingDecision::new(
                    0,
                    ctx.actor,
                    kind,
                    String::new(),
                    serde_json::json!({ "card": card_id }),
                )))
            } else {
                if let Some((good, amount)) = options.first() {
                    handle_on_play_gain(ctx, player, good, *amount)?;
                }
                EffectResult::Resolved
            }
        }
        CardEffect::OnPlayGainPerStored {
            stored,
            divisor,
            good,
            amount,
        } => handle_on_play_gain_per_stored(ctx, player, stored, *divisor, good, *amount)?,
        CardEffect::OnPlayGainIfHouse {
            house,
            rooms,
            good,
            amount,
        } => handle_on_play_gain_if_house(ctx, player, house, *rooms, good, *amount)?,
        CardEffect::OnPlayGainIfRoomCount {
            rooms,
            good,
            amount,
        } => handle_on_play_gain_if_room_count(ctx, player, *rooms, good, *amount)?,
        CardEffect::OnPlayGainByEmptyFields { good, tiers } => {
            handle_on_play_gain_by_empty_fields(ctx, player, good, tiers)?
        }
        CardEffect::OnPlayGainByAnimalTiers {
            animal,
            good,
            tiers,
        } => {
            let amount = crate::cards::animal_threshold_gain(ctx.player, *animal, tiers);
            handle_on_play_gain(ctx, player, good, amount)?
        }
        CardEffect::OnPlayExchange {
            give,
            receive,
            give_is_cost,
            optional,
            cap,
        } => handle_on_play_exchange(ctx, player, give, receive, *give_is_cost, *optional, *cap)?,
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds,
            good,
            amount,
        } => {
            handle_on_play_gain_if_remaining_rounds(ctx, player, *remaining_rounds, good, *amount)?
        }
        CardEffect::OnPlayGainByRemainingRounds { good, rows } => {
            handle_on_play_gain_by_remaining_rounds(ctx, player, good, rows)?
        }
        CardEffect::OnPlayFirstOccupationImprovementBonus => {
            crate::cards::award_first_occupation_improvement_bonus(
                ctx.card_set,
                ctx.player,
                card_id,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayUnstartedStageBonus => {
            crate::cards::award_unstarted_stage_bonus(ctx.player, round_now)?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayRegisterBoardSpaceOccPayment { rule } => {
            handle_on_play_register_board_space_occ_payment(ctx, rule)?
        }
        CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal {
            space,
            animal,
            add_amount,
            gain_grain,
            gain_food_per_animal,
        } => handle_on_play_add_animal_to_space_and_gain_per_space_animal(
            ctx,
            *space,
            *animal,
            *add_amount,
            *gain_grain,
            *gain_food_per_animal,
        )?,
        CardEffect::BeforeFinalHarvestTakeBoardBuildingResources => {
            handle_before_final_harvest_take_board_building_resources(ctx)?
        }
        CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace => {
            handle_work_phase_start_take_building_material_from_rich_space(ctx)?
        }
        CardEffect::StartRoundPlaceFoodAndPlayMinor { space, food_amount } => {
            handle_start_round_place_food_and_play_minor(ctx, *space, *food_amount)?
        }
        CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
            card_id,
            spaces,
            give_good,
            give_amount,
            place_on_space,
            place_only_if_min_players,
            is_extra_good,
            gain_goods,
            gain_animal,
            gain_bonus_points,
            plow_fields,
        } => handle_after_worker_space_return_or_place_exchange(
            ctx,
            card_id,
            spaces,
            *give_good,
            *give_amount,
            *place_on_space,
            *place_only_if_min_players,
            *is_extra_good,
            gain_goods,
            *gain_animal,
            *gain_bonus_points,
            *plow_fields,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker {
            card_id,
            pair,
            give_good,
            give_amount,
        } => handle_after_worker_space_place_on_other_and_extra_worker(
            ctx,
            card_id,
            *pair,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpaceExtraAccumulationPlacement { card_id, spaces } => {
            handle_after_worker_space_extra_accumulation_placement(
                ctx,
                card_id,
                spaces,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerSpacePlacePersonOnCardForResources {
            card_id,
            spaces,
            food_cost,
        } => handle_after_worker_space_place_person_on_card_for_resources(
            ctx,
            card_id,
            spaces,
            *food_cost,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpaceExtraPlacementAnySpace { card_id, spaces } => {
            handle_after_worker_space_extra_placement_any_space(ctx, card_id, spaces, trigger_data)?
        }
        CardEffect::AfterWorkerSpacePlaceAndBuildFences {
            card_id,
            spaces,
            give_good,
            give_amount,
        } => handle_after_worker_space_place_and_build_fences(
            ctx,
            card_id,
            spaces,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerForestReturnToPlayFreeOcc {
            card_id,
            space,
            give_good,
            give_amount,
        } => handle_after_worker_forest_return_to_play_free_occ(
            ctx,
            card_id,
            *space,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlayOccupationIfLessonsOccupied {
            card_id,
            space,
            food_cost,
        } => handle_after_worker_space_play_occupation_if_lessons_occupied(
            ctx,
            card_id,
            *space,
            *food_cost,
            trigger_data,
        )?,
        CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial {
            card_id,
            min_on_space,
        } => handle_after_worker_any_space_take_building_material(
            ctx,
            card_id,
            *min_on_space,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPairTakeOther { card_id, pair } => {
            handle_after_worker_pair_take_other(ctx, card_id, *pair, trigger_data)?
        }
        CardEffect::AfterWorkerAnimalSpaceLeaveOne {
            card_id,
            spaces,
            gain_food,
            gain_grain,
        } => handle_after_worker_animal_space_leave_one(
            ctx,
            card_id,
            spaces,
            *gain_food,
            *gain_grain,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPairMoveFoodGainCattle { card_id, pair } => {
            handle_after_worker_pair_move_food_gain_cattle(ctx, card_id, *pair, trigger_data)?
        }
        CardEffect::OnPlayPayAnimal { animal, amount } => {
            crate::field_sow_occ_ops::remove_animals_from_any_location(
                ctx.player, *animal, *amount,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
            handle_on_play_gain_per_improvement_played(ctx, player, good, *amount)?
        }
        CardEffect::OnPlayGainPerCount {
            count_kind,
            good,
            amount,
        } => handle_on_play_gain_per_count(ctx, player, count_kind, good, *amount)?,
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { good, amount } => {
            handle_on_play_gain_if_harvests_equal_occupations(
                ctx, player, good, *amount, round_now,
            )?
        }
        CardEffect::OnPlayPlowField {
            fields,
            adjacent,
            vegetable_only,
        } => handle_on_play_plow_field(ctx, *fields, *adjacent, *vegetable_only)?,
        CardEffect::OnPlayGainAnimal { animal, amount } => {
            handle_on_play_gain_animal(ctx, card_id, animal, *amount)?
        }
        // D007: effect_condition_holds selected the current round's
        // single exact-match row, so grant that row unconditionally.
        CardEffect::OnPlayGainIfRound { good, amount, .. }
        | CardEffect::OnPlayGainIfPlayerCount { good, amount, .. } => {
            handle_on_play_gain(ctx, player, good, *amount)?
        }
        CardEffect::OnPlayGainAmountEqualRound { good } => {
            handle_on_play_gain(ctx, player, good, u32::from(ctx.round))?
        }
        CardEffect::OnPlayGainEachOtherPlayer { .. } => EffectResult::Resolved,
        // A001/C002/E001: free stable builds (A001: one-cell pasture
        // only); sites picked deterministically inside the handler.
        // C089 厩の親方 pays 1 wood and is optional ("you may"), so the
        // build is left to the post-work `AfterCardPlay` scan, which offers
        // the owner a `BuildStable` accept/decline decision
        // (`on_play_real_actions::paid_on_play_stable_offer`). Building here
        // would spend the owner's wood without their choice.
        CardEffect::OnPlayBuildStable {
            amount,
            wood_cost,
            scope,
        } => {
            if ctx
                .card_set
                .definition(card_id)
                .is_some_and(crate::on_play_real_actions::is_shelter)
                && trigger_data
                    .space
                    .is_some_and(crate::on_play_real_actions::shelter_work_space)
            {
                // The ordinary worker path offers the choice after the card is in play.
                EffectResult::Resolved
            } else if ctx.card_set.definition(card_id).is_some_and(|card| {
                crate::on_play_real_actions::paid_on_play_stable_build_cost(card)
                    == Some(*wood_cost)
            }) {
                // Optional paid build: offered after the play completes.
                EffectResult::Resolved
            } else {
                handle_on_play_build_stable(ctx, player, *amount, *wood_cost, *scope)?
            }
        }
        CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows
        | CardEffect::OnPlayCarriageTrip => EffectResult::Resolved,
        CardEffect::OnPlayRenovate {
            cost,
            optional,
            target_house,
        } => handle_on_play_renovate(ctx, *cost, *optional, *target_house)?,
        // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
        CardEffect::OnPlayBuildPasture { spaces } => {
            handle_on_play_build_pasture(ctx, player, *spaces)?
        }
        // E094 預言者: the granted normal-cost fence action; no legal or
        // affordable site resolves as a clean no-op.
        CardEffect::OnPlayBuildFences => handle_on_play_build_fences(ctx)?,
        // C072 収穫祭計画: owned by `dispatch_play`'s dedicated scan (the
        // immediate field phase plus the pausing improvement grant cannot
        // run inside this Before-phase scan); dormant here so a stray
        // generic-scan reach resolves as a no-op instead of double-yielding.
        CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => EffectResult::Resolved,
        CardEffect::OnPlayRunFieldPhaseOnlyOwner => EffectResult::Resolved,
        // C135/D135/D136/E136: highest unstarted-rounds tier grants the resource and
        // then resolves its configured free-pasture or normal-cost fence effect.
        CardEffect::OnPlayUnstartedRoundsWoodAndFence {
            good,
            thresholds,
            fence_spaces,
            build_fences_action,
        } => handle_on_play_unstarted_rounds_wood_and_fence(
            ctx,
            player,
            good,
            thresholds,
            *fence_spaces,
            *build_fences_action,
        )?,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. }
            if card_id == "A003" || card_id == "B003" =>
        {
            EffectResult::Resolved
        }
        CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
            handle_on_play_draw_play_or_pass_occupation(ctx, player, *food_cost, player_count)?
        }
        CardEffect::OnPlayGainByHandOccupationCount { bands } => {
            handle_on_play_gain_by_hand_occupation_count(ctx, player, bands)?
        }
        CardEffect::OnPlayExchangeGain {
            give,
            give_amount,
            receive,
            receive_amount,
        } => {
            if card_id == "C057" || card_id == "C143" {
                // C057 Crudite / C143 Stone Buyer: the printed on-play purchase
                // is optional and offered once by the interruptible post-play
                // scan (`post_play_offer`); paying it unconditionally here
                // would deny the printed decline.
                EffectResult::Resolved
            } else {
                handle_on_play_exchange_gain(
                    ctx,
                    player,
                    give,
                    *give_amount,
                    receive,
                    *receive_amount,
                )?
            }
        }
        CardEffect::OnPlayGainOrExchangeAnimal {
            gain_good,
            gain_amount,
            pay_good,
            pay_amount,
            animal,
        } => {
            if card_id == "B009" {
                EffectResult::Resolved
            } else {
                handle_on_play_gain_or_exchange_animal(
                    ctx,
                    player,
                    gain_good,
                    *gain_amount,
                    pay_good,
                    *pay_amount,
                    animal,
                )?
            }
        }
        CardEffect::OnPlayGainEachWithAtLeast {
            goods,
            threshold,
            amount,
        } => handle_on_play_gain_each_with_at_least(ctx, player, goods, *threshold, *amount)?,
        CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
            handle_on_play_gain_per_matching_improvement(ctx, player, pairs)?
        }
        CardEffect::OnPlayGainInRounds {
            rounds,
            goods,
            points,
        } => handle_on_play_gain_in_rounds(ctx, rounds, goods, *points)?,
        // A019/A044/A047/B020/D043: place the payload(s) on the upcoming
        // round spaces and record them on the owner.
        CardEffect::OnPlayScheduleNonWoodHouse {
            good,
            amount,
            rounds,
        } => {
            schedule_next_round_goods(ctx, card_id, *good, *amount, *rounds);
            EffectResult::Resolved
        }
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets,
            payloads,
            action,
            from_supply,
        } => handle_on_play_place_on_round_spaces(
            ctx,
            card_id,
            targets,
            payloads,
            action.as_ref(),
            *from_supply,
        )?,
        // B041's user choice is materialized by the action layer before
        // play dispatch; a raw metadata effect is intentionally inert.
        CardEffect::OnPlayPlaceAlternatingPayloads { .. } => EffectResult::Resolved,
        // B065's paid-material choice is materialized by the action layer
        // (`selected_paid_material_round_space_card_set`) before play
        // dispatch, exactly like B041 above; a raw metadata effect is
        // intentionally inert here. `PlayMinor` without a choice is rejected
        // upstream, so the production path always materializes first.
        CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => EffectResult::Resolved,
        // E139's chosen future round is materialized by the action layer
        // (`selected_round_space_card_set`) before play dispatch, exactly
        // like B041 above. A raw metadata effect therefore only reaches
        // here when the card was played without an explicit selection:
        // in round 14 there is no future round to choose, so it resolves
        // as a no-op; earlier rounds fail closed instead of silently
        // dropping the placement.
        CardEffect::OnPlayPlaceFoodOnChosenFutureRound => {
            if ctx.round >= 14 {
                EffectResult::Resolved
            } else {
                return Err(
                    "E139 future-round placement requires an explicit play-time selection".into(),
                );
            }
        }
        // C117 補助作業員 (Legworker): gain 1 wood when using an action space
        // orthogonally adjacent to a space where you already have a worker.
        // This triggers in the After phase when a worker is placed.
        // We need a new CardEffect variant or handle via PassiveRule.
        // The PassiveRule::OrthogonalAdjacentWood sets a flag; the actual gain
        // happens in dispatch_after_worker when checking used spaces.
        // On-play effects handled by apply_on_play_effects in the play path
        // for the legacy API; here the Before-phase scan resolves them for
        // the production path.
        CardEffect::OnPlayImmediateAction { kind } => {
            // B123/B127 are optional purchases: the interactive path offers
            // them once after the play settles (post-play scan), so the
            // greedy immediate resolver must not apply them here.
            if !crate::on_play_immediate_batch_ops::is_deferred_optional_on_play(*kind) {
                crate::on_play_immediate_batch_ops::resolve_immediate_on_play(
                    ctx.player,
                    ctx.card_set,
                    Some(ctx.improvement_market),
                    ctx.round,
                    *kind,
                )?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayRebuildPasturesWithFreeFences { free_fences } => {
            crate::pass_left_special_ops::apply_c001_overhaul_auto(
                ctx.player,
                usize::from(*free_fences),
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayAddGoodToSingleRemainingFields => {
            crate::pass_left_special_ops::apply_c008_plant_fertilizer(ctx.player);
            EffectResult::Resolved
        }
        CardEffect::OnPlayPlowZigzagField => {
            // Ordinary worker plays pause in the post-work AfterCardPlay scan
            // so the owner can choose a zigzag completion or decline; every
            // other route keeps the deterministic first-candidate plow.
            let defer_to_owner_choice = match ctx.card_set.definition(card_id) {
                Some(card) => {
                    crate::on_play_real_actions::can_defer_d001(card, &*ctx.player)
                        && crate::on_play_real_actions::d001_work_space(trigger_data.space)
                }
                None => false,
            };
            if !defer_to_owner_choice {
                crate::pass_left_special_ops::apply_d001_zigzag_plow(ctx.player);
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayReturnWorkerFromSpace { .. } => {
            // Engine play arm executes worker return against PublicState.used_by_player.
            EffectResult::Resolved
        }
        CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn => {
            // Engine play arm offers the optional move against
            // `round_placement_history` (apply_post_play_engine_effects).
            EffectResult::Resolved
        }
        CardEffect::OnPlayDiscardGrainFieldForWood { wood_per_grain } => {
            // Ordinary worker plays pause in the post-work AfterCardPlay scan
            // so the owner chooses which sown grain field to discard; every
            // other route keeps the deterministic auto-selection.
            let defer_to_owner_choice = match ctx.card_set.definition(card_id) {
                Some(card) => {
                    crate::on_play_real_actions::can_defer_e004(card, &*ctx.player)
                        && crate::on_play_real_actions::e004_work_space(trigger_data.space)
                }
                None => false,
            };
            if !defer_to_owner_choice {
                crate::pass_left_special_ops::apply_e004_lightning_strike(
                    ctx.player,
                    *wood_per_grain,
                )?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count } => {
            let defer_to_owner_choice = ctx
                .card_set
                .definition(card_id)
                .is_some_and(|card| {
                    ctx.accumulations.as_deref().is_some_and(|acc| {
                        crate::on_play_real_actions::can_defer_e005(
                            card,
                            acc,
                            player_count,
                            trigger_data.space,
                        )
                    })
                });
            if !defer_to_owner_choice {
                if let Some(acc) = ctx.accumulations.as_deref_mut() {
                    crate::pass_left_special_ops::apply_e005_night_loot_auto(
                        ctx.player,
                        acc,
                        player_count,
                        usize::from(*count),
                    )?;
                }
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayAddStoneToEmptyFields { good: _, amount } => {
            handle_on_play_add_stone_to_empty_fields(ctx, player, *amount)?
        }
        CardEffect::OnPlayGainPerCompletedRoundDiv {
            good,
            divisor,
            amount,
        } => {
            let amt = u32::from(round_now.saturating_sub(1))
                .checked_div(*divisor)
                .unwrap_or(0)
                * *amount;
            handle_on_play_gain(ctx, player, good, amt)?
        }
        CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { good, cap } => {
            let own_other_occs = ctx
                .player
                .played_cards
                .iter()
                .filter(|id| {
                    id.as_str() != card_id
                        && ctx
                            .card_set
                            .definition(id)
                            .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            if own_other_occs == 0 {
                let total_other_occs: u32 = all_players
                    .iter()
                    .enumerate()
                    .map(|(idx, p)| {
                        p.played_cards
                            .iter()
                            .filter(|id| {
                                !(idx == player && id.as_str() == card_id)
                                    && ctx.card_set.definition(id).is_some_and(|d| {
                                        d.kind == crate::cards::CardKind::Occupation
                                    })
                            })
                            .count() as u32
                    })
                    .sum();
                let amt = total_other_occs.min(*cap);
                handle_on_play_gain(ctx, player, good, amt)?
            } else {
                EffectResult::Resolved
            }
        }
        CardEffect::OnPlayChoiceGain { .. }
        | CardEffect::OnPlayChoiceAndBonusGain { .. }
        | CardEffect::OnPlayReturnStablesForGood { .. }
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. } => {
            // Resolved by the engine's PlayMinorChoice arm (choice index /
            // stable return count is action data): keep the scan a no-op so
            // plain PlayMinor cannot double-resolve it.
            EffectResult::Resolved
        }
        // E167: owned by `dispatch_play`'s dedicated affected-player queue
        // scan; the generic Before scan must never resolve it a second time.
        CardEffect::OnPlayEachPlayerChooseGain { .. } => EffectResult::Resolved,
        // C146: owned by `dispatch_play`'s dedicated placement scan; the
        // generic Before scan must never resolve it a second time.
        CardEffect::OnPlayPlaceResourcePairsOnImprovements => EffectResult::Resolved,
        CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople => {
            let rooms = ctx.player.rooms() as u32;
            let extra = u32::from(ctx.player.rooms() > usize::from(ctx.player.family));
            handle_on_play_gain(ctx, player, &Good::Wood, rooms + extra)?
        }
        CardEffect::OnPlayExchangeAnimal {
            give,
            give_amount,
            receive,
            receive_amount,
        } => {
            crate::cards::remove_animals_any(ctx.player, *give, *give_amount)?;
            crate::cards::auto_place_animals_with_capacity(
                ctx.player,
                *receive,
                *receive_amount,
                &ctx.card_set.definitions,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainWoodPerAccumulationSpace => {
            // Legacy direct callers only supply distinct used spaces. The live
            // card-play dispatcher resolves the effect with the worker count
            // from the occupancy ledger before this fallback is needed.
            let count = ctx
                .used_spaces
                .iter()
                .filter(|&&space| crate::bonus_scoring_ops::is_accumulation_space(space))
                .count() as u32;
            handle_on_play_gain(ctx, player, &Good::Wood, count)?
        }
        CardEffect::OnPlaySowCrop { crop, max_fields } => {
            crate::cards::sow_first_empty_field(ctx.player, *crop, *max_fields)?;
            EffectResult::Resolved
        }
        // Card counter effects
        CardEffect::OnPlayPlaceOnCard { good, amount } => {
            handle_on_play_place_on_card(ctx, player, card_id, good, *amount)?
        }
        CardEffect::OnPlayOccupationGainAllFromCard { good } => {
            handle_on_play_occupation_gain_all_from_card(ctx, player, card_id, good)?
        }
        CardEffect::OnPlayPlaceFieldTilesOnCard { amount } => {
            handle_on_play_place_field_tiles_on_card(ctx, player, card_id, *amount)?
        }
        CardEffect::OnPlayPlaceFencesOnCard { amount } => {
            handle_on_play_place_fences_on_card(ctx, player, card_id, *amount)?
        }
        CardEffect::OnPlayGainPerRemainingRound {
            good,
            amount,
            bonus_points,
        } => handle_on_play_gain_per_remaining_round(ctx, player, good, *amount, *bonus_points)?,
        CardEffect::OnPlayGainByMajorImprovementsThresholds { good, tiers } => {
            let major_count = crate::multi_role_card_ops::major_improvement_count(
                &ctx.card_set.definitions,
                ctx.player,
            );
            let grant = tiers
                .iter()
                .filter(|(min_majors, _)| major_count >= *min_majors)
                .map(|(_, amount)| *amount)
                .max()
                .unwrap_or(0);
            if grant > 0 {
                let next = ctx
                    .player
                    .supply
                    .get(*good)
                    .checked_add(grant)
                    .ok_or("resource overflow")?;
                ctx.player.supply.set(*good, next);
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainBySpace {
            space,
            good,
            on_space_amount,
            other_amount,
        } => {
            let amount = if trigger_data.space == Some(*space) {
                *on_space_amount
            } else {
                *other_amount
            };
            handle_on_play_gain(ctx, player, good, amount)?
        }
        CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => EffectResult::Resolved,
        // E138: queued by the engine's post-work AfterCardPlay scan; the
        // generic resolve path must not queue a second decision.
        CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => EffectResult::Resolved,
        // E097: the follow-up offer is created by `dispatch_play`'s dedicated
        // E097 branch after the Before phase (the play executor cannot pause
        // inside Before, Issue #268 R2-P0-2). The generic Before scan must
        // never queue a second decision.
        CardEffect::OnPlayBeneficiaryPlay => EffectResult::Resolved,
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_on_play: {effect:?}"
            ))
        }
    })
}
