//! Round-start card effect resolution.
//! Extracted mechanically from `src/card_events/resolve.rs` (Issue #3409) with no behavior changes.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_start_round(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        CardEffect::StartRoundGain {
            good,
            amount,
            house,
            rooms,
        } => handle_start_round_gain(ctx, player, good, *amount, house, rooms)?,
        CardEffect::StartRoundGainIfFoodAtLeastRound { good, amount } => {
            handle_start_round_gain_if_food_at_least_round(ctx, player, good, *amount, round_now)?
        }
        CardEffect::StartRoundGainIfNoMinorPlayed { good, amount } => {
            handle_gain_if_no_minor_played(ctx, player, good, *amount)?
        }
        // B114 子なし: family exactly N + rooms >= M (handler judges).
        CardEffect::StartRoundGainIfFamilyAndRooms {
            family,
            rooms_at_least,
            good,
            amount,
        } => handle_start_round_gain_if_family_and_rooms(
            ctx,
            player,
            *family,
            *rooms_at_least,
            good,
            *amount,
        )?,
        // A157 ボヘミアン: Lessons occupants >= min (handler judges).
        CardEffect::StartRoundGainIfLessonsOccupants { min, good, amount } => {
            handle_start_round_gain_if_lessons_occupants(ctx, player, *min, good, *amount)?
        }
        // A049 営巣地: accumulation >= min and grew this round.
        CardEffect::StartRoundGainIfAccumulationGrew {
            space,
            min,
            good,
            amount,
        } => {
            handle_start_round_gain_if_accumulation_grew(ctx, player, *space, *min, good, *amount)?
        }
        // D054 マスの池: accumulation >= min (no grew-this-round
        // requirement) -> gain.
        CardEffect::StartRoundGainIfAccumulationAtLeast {
            space,
            min,
            good,
            amount,
        } => handle_start_round_gain_if_accumulation_at_least(
            ctx, player, *space, *min, good, *amount,
        )?,
        // C157 資源分析者: strictly more than every other player in at least
        // `min_kinds` building-resource kinds -> gain `amount` of `good`.
        CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll {
            min_kinds,
            good,
            amount,
        } => handle_start_round_gain_if_more_building_resources_than_all(
            ctx,
            player,
            all_players,
            *min_kinds,
            good,
            *amount,
        )?,
        // C159 漁師の友人: the food standing on `higher` exceeds the food on
        // `lower` -> gain the positive difference in `good`.
        CardEffect::StartRoundGainAccumulationDifference {
            higher,
            lower,
            good,
        } => handle_start_round_gain_accumulation_difference(ctx, *higher, *lower, good)?,
        // C067 ミネラルフィーダー: non-harvest round + pasture animals.
        CardEffect::StartRoundGainIfNoHarvestAndAnimals {
            animal,
            min,
            good,
            amount,
        } => handle_start_round_gain_if_no_harvest_and_animals(
            ctx, player, *animal, *min, good, *amount, round_now,
        )?,
        CardEffect::StartRoundGainInRounds {
            rounds,
            goods,
            points,
        } => handle_start_round_gain_in_rounds(ctx, rounds, goods, *points)?,
        // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064)
        CardEffect::StartRoundPlowFieldIfHouse {
            house,
            food_cost,
            fields,
        } => handle_start_round_plow_field_if_house(
            ctx,
            player,
            house,
            *food_cost,
            *fields,
            trigger_data,
        )?,
        CardEffect::StartRoundCopyUnusedRoundSpace { max_round } => {
            handle_start_round_copy_unused_round_space(
                ctx,
                player,
                *max_round,
                round_now,
                trigger_data,
            )?
        }
        CardEffect::StartRoundPlayCardIfStoneHouse {
            occupation_food_cost,
        } => handle_start_round_play_card_if_stone_house(
            ctx,
            player,
            *occupation_food_cost,
            trigger_data,
        )?,
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { good, amount } => {
            handle_start_round_gain_if_goods_on_round_spaces(
                ctx,
                player,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::StartRoundExchangeForFoodAndPoints {
            give_animal,
            give_grain,
            give_vegetable,
            receive_food,
            receive_points,
        } => handle_start_round_exchange_for_food_and_points(
            ctx,
            player,
            *give_animal,
            *give_grain,
            *give_vegetable,
            *receive_food,
            *receive_points,
            trigger_data,
        )?,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces {
            grain_cost,
            food_per_space,
            num_spaces,
        } => handle_start_round_place_food_on_next_round_spaces(
            ctx,
            player,
            *grain_cost,
            *food_per_space,
            *num_spaces,
            trigger_data,
        )?,
        // B018 (+ A044/A047/D043): collect this card's own action-less
        // deliveries for the round that just opened. A019/B020 also carry
        // this effect, but their reserved plow is an owner choice.
        CardEffect::StartRoundCollectOwnRoundSpace => {
            handle_start_round_collect_own_round_space(ctx, card_id)?
        }
        // Round-start / preparation-phase cards (B070/B110/A096/B116/
        // B089/C103/E102) and the work-phase-start card (A076).
        CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => {
            if card_id == "B070" {
                // B070 新規購入: offered through the resumable round-boundary
                // channel (`round_boundary::start_opening_offers`) so the
                // printed "may" is the owner's choice.
                EffectResult::Resolved
            } else {
                handle_start_round_buy_crops_if_harvest_round(ctx, offers)?
            }
        }
        CardEffect::StartRoundGainIfStoneStock {
            good,
            amount,
            round14_good,
            round14_amount,
        } => handle_start_round_gain_if_stone_stock(
            ctx,
            good,
            *amount,
            round14_good,
            *round14_amount,
            round_now,
        )?,
        CardEffect::StartRoundGainIfStoneSpaceRevealed { good, amount } => {
            handle_start_round_gain_if_stone_space_revealed(ctx, good, *amount, trigger_data)?
        }
        CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed => {
            handle_start_round_family_growth_if_stone_space_revealed(ctx, trigger_data)?
        }
        CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse {
            wood_animal,
            clay_animal,
            stone_animal,
        } => handle_start_round_gain_animal_per_unoccupied_room_by_house(
            ctx,
            *wood_animal,
            *clay_animal,
            *stone_animal,
        )?,
        CardEffect::StartRoundGainIfReedBedReceivedReed { good, amount } => {
            handle_start_round_gain_if_reed_bed_received_reed(ctx, good, *amount)?
        }
        CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => {
            if card_id == "B089" {
                // B089 馬手: offered through the resumable round-boundary
                // channel (`round_boundary::start_opening_offers`) so the
                // printed "may" is the owner's choice.
                EffectResult::Resolved
            } else {
                handle_start_round_build_stable_if_stone_house(ctx, *wood_cost)?
            }
        }
        // E088 柵作りの達人: stone-house-gated optional wood-for-fences
        // payment (handler judges house, plan and buildability).
        CardEffect::StartRoundBuildFencesIfStoneHouse { options } => {
            handle_start_round_build_fences_if_stone_house(ctx, options)?
        }
        CardEffect::StartRoundChooseExchange { options } => {
            if card_id == "C143" {
                // Offered once per round by the resumable round-boundary
                // queue (start_opening_offers) so the printed "may" is a choice.
                EffectResult::Resolved
            } else {
                handle_start_round_choose_exchange(ctx, options)?
            }
        }
        // E126 収税官: stone-house-gated round-start choice gain
        // (handler judges the house, like StartRoundBuildStableIfStoneHouse).
        CardEffect::StartRoundChooseGainIfStoneHouse { options } => {
            if card_id == "E126" {
                // The mandatory choice is settled by the opening offer queue.
                EffectResult::Resolved
            } else {
                handle_start_round_choose_gain_if_stone_house(ctx, options)?
            }
        }
        CardEffect::StartRoundBuyGoodForFamilyFood { .. } if card_id == "E102" => {
            EffectResult::Resolved
        }
        CardEffect::StartRoundBuyGoodForFamilyFood { options } => {
            handle_start_round_buy_good_for_family_food(ctx, options)?
        }
        CardEffect::StartRoundGainFromCard {
            good,
            amount,
            condition,
        } => handle_start_round_gain_from_card(ctx, player, card_id, good, *amount, *condition)?,
        CardEffect::StartRoundMoveAllFromCardInRounds { rounds, goods } => {
            if rounds.matches(round_now) {
                for good in goods {
                    // The counter handler caps the withdrawal at the stored amount.
                    handle_start_round_gain_from_card(
                        ctx,
                        player,
                        card_id,
                        good,
                        u32::MAX,
                        crate::cards::RoundStartCardCondition::None,
                    )?;
                }
            }
            EffectResult::Resolved
        }
        CardEffect::StartRoundCardChoice {
            food_move_amount,
            food_discard_amount,
        } => handle_start_round_card_choice(
            ctx,
            player,
            card_id,
            *food_move_amount,
            *food_discard_amount,
        )?,
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_start_round: {effect:?}"
            ))
        }
    })
}
