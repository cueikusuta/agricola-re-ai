//! Shared effect execution. Callers own eligibility, budgets and pause/resume state.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ResolutionRoute {
    PhaseScan,
    ChosenOrder,
}

pub(super) fn resolve_effect(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    // Dispatch to handler
    Ok(match effect {
        // Never fires via the generic phase scan (see
        // effect_condition_holds); dispatch_play's after-play scan owns it.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
        // Never fires via the generic phase scan; dispatch_play's after-play
        // scan for improvements owns it.
        CardEffect::AfterImprovementPlayedGain { .. } => EffectResult::Resolved,
        CardEffect::AfterOccupationGain { .. } => EffectResult::Resolved,
        CardEffect::CardStackLoad { .. }
        | CardEffect::CardStackLoadMultiset { .. }
        | CardEffect::AfterWorkerPopCardStack { .. }
        | CardEffect::AfterWorkerTakeFromCardStack { .. }
        | CardEffect::HarvestFieldPopCardStack
        | CardEffect::CardStackFreeTakeTop { .. }
        | CardEffect::CardStackFreeBuyMultiset { .. }
        | CardEffect::CardStackFreeDepositUniqueForGain { .. }
        | CardEffect::CardStackGrantOnAchievement { .. }
        | CardEffect::AfterAnyTakeGainFromCardStack { .. } => EffectResult::Resolved,
        // B049 天秤: never fires via the generic phase scan;
        // dispatch_play's two after-play scans own it.
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
            EffectResult::Resolved
        }
        #[cfg(test)]
        CardEffect::PendingProbe { options } => {
            handle_pending_probe(ctx, player, card_id, options.clone(), trigger_data)?
        }
        CardEffect::Prerequisite { rule } => {
            handle_prerequisite(ctx, player, card_id, rule, trigger_data)?
        }
        CardEffect::OnPlayGain { good, amount } => handle_on_play_gain(ctx, player, good, *amount)?,
        CardEffect::OnPlayGainChoice { options } => {
            if let Some((good, amount)) = options.first() {
                handle_on_play_gain(ctx, player, good, *amount)?;
            }
            EffectResult::Resolved
        }
        CardEffect::AnimalHolding {
            kind,
            capacity,
            unused_food_yield,
        } => handle_animal_holding(ctx, player, card_id, kind, capacity, *unused_food_yield),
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
        CardEffect::OnPlayGainByUnstartedRounds { good, thresholds } => {
            handle_on_play_gain_by_unstarted_rounds(ctx, player, good, thresholds)?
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
        CardEffect::OnPlayGainIfRound { good, amount, .. } => {
            handle_on_play_gain(ctx, player, good, *amount)?
        }
        // A001/C002/E001: free stable builds (A001: one-cell pasture
        // only); sites picked deterministically inside the handler.
        CardEffect::OnPlayBuildStable {
            amount,
            wood_cost,
            scope,
        } => handle_on_play_build_stable(ctx, player, *amount, *wood_cost, *scope)?,
        CardEffect::OnPlayRenovate {
            cost,
            optional,
            target_house,
        } => handle_on_play_renovate(ctx, *cost, *optional, *target_house)?,
        // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
        CardEffect::OnPlayBuildPasture { spaces } => {
            handle_on_play_build_pasture(ctx, player, *spaces)?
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
            handle_on_play_exchange_gain(ctx, player, give, *give_amount, receive, *receive_amount)?
        }
        CardEffect::OnPlayGainOrExchangeAnimal {
            gain_good,
            gain_amount,
            pay_good,
            pay_amount,
            animal,
        } => handle_on_play_gain_or_exchange_animal(
            ctx,
            player,
            gain_good,
            *gain_amount,
            pay_good,
            *pay_amount,
            animal,
        )?,
        CardEffect::Passive { rule } => handle_passive(ctx, player, rule)?,
        CardEffect::OnPlayGainEachWithAtLeast {
            goods,
            threshold,
            amount,
        } => handle_on_play_gain_each_with_at_least(ctx, player, goods, *threshold, *amount)?,
        CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
            handle_on_play_gain_per_matching_improvement(ctx, player, pairs)?
        }
        CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        } => handle_after_worker_gain(ctx, player, space, good, *amount, trigger_data)?,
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
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, good } => {
            handle_after_worker_gain_other_accumulation_food(
                ctx,
                player,
                space,
                good,
                trigger_data,
            )?
        }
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
        CardEffect::AfterWorkerScheduleFood { space, rounds } => {
            handle_after_worker_schedule_food(ctx, space, *rounds, trigger_data)?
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
            space,
            give,
            *give_amount,
            receive,
            *receive_amount,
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
        // A018 車輪鋤
        CardEffect::AfterWorkerSpacePlowFields { spaces, amount } => {
            handle_after_worker_space_plow_fields(ctx, spaces, *amount, trigger_data)?
        }
        // D020 折り返し鋤 (and shared card-field-tile plow foundation)
        CardEffect::AfterWorkerPlowFromCard {
            spaces,
            max_per_use,
        } => worker::handle_after_worker_plow_from_card(
            ctx,
            spaces,
            *max_per_use,
            trigger_data,
            card_id,
        )?,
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
            handle_after_worker_space_bake_bread(ctx, spaces, trigger_data)?
        }
        // BeforeWorkerSpace triggers (C112 脱穀者, D016 木製ホエイ桶, etc.)
        CardEffect::BeforeWorkerSpaceGain {
            spaces,
            good,
            amount,
        } => handle_before_worker_space_gain(ctx, spaces, *good, *amount, trigger_data)?,
        CardEffect::BeforeWorkerSpaceOptionalExchange {
            spaces,
            give,
            give_amount,
            receive,
            receive_amount,
        } => handle_before_worker_space_optional_exchange(
            ctx,
            card_id,
            spaces,
            *give,
            *give_amount,
            *receive,
            *receive_amount,
            trigger_data,
        )?,
        CardEffect::BeforeWorkerSpaceBuildStable { spaces, wood_cost } => {
            handle_before_worker_space_build_stable(ctx, card_id, spaces, *wood_cost, trigger_data)?
        }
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
        // B161 軟弱者: unused >= min accumulation exists.
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { min, gains } => {
            handle_after_worker_unused_accumulation_at_least_gain(ctx, *min, gains, trigger_data)?
        }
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
        // before_bake_bread foundation effects are dispatched directly by
        // `apply_before_bake_gains` and `dispatch_before_work_step`.
        CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
        | CardEffect::BeforeBakeOptionalExchange { .. } => EffectResult::Resolved,
        CardEffect::AfterSowGain { good, amount } => {
            handle_after_sow_gain(ctx, player, good, *amount, trigger_data)?
        }
        CardEffect::AfterSowGainPerDistinctCrop { amount } => {
            handle_after_sow_gain_per_distinct_crop(ctx, player, *amount, trigger_data)?
        }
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
        CardEffect::AfterAnimalAcquisitionBonusPoints {
            animal,
            threshold,
            points,
            food,
        } => handle_after_animal_acquisition_bonus_points(
            ctx, card_id, *animal, *threshold, *points, *food,
        )?,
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
        // C067 ミネラルフィーダー: non-harvest round + pasture animals.
        CardEffect::StartRoundGainIfNoHarvestAndAnimals {
            animal,
            min,
            good,
            amount,
        } => handle_start_round_gain_if_no_harvest_and_animals(
            ctx, player, *animal, *min, good, *amount, round_now,
        )?,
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
        CardEffect::AfterClayConstructionGain { good, amount } => {
            handle_after_clay_construction_gain(ctx, player, good, *amount, trigger_data)?
        }
        // D081 屋根梯子 (Roof Ladder): fixed 1-stone gain after each
        // renovation; unconditional once the condition holds.
        CardEffect::AfterRenovationGain { good, amount } => {
            handle_after_renovation_gain(ctx, good, *amount, trigger_data)?
        }
        CardEffect::AfterFieldGainedGain { .. }
        | CardEffect::AfterFieldGainedOptionalExchange { .. } => EffectResult::Resolved,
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
        CardEffect::AfterRoomConstructionGain { good, amount, .. } => {
            handle_after_room_construction_gain(ctx, good, *amount, trigger_data)?
        }
        CardEffect::AfterRoomConstructionFamilyGrowth { cost } => {
            handle_after_room_construction_family_growth(ctx, cost, trigger_data, card_id)?
        }
        CardEffect::AfterRoomConstructionPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
            once_per_game,
        } => handle_after_room_construction_place_on_round_spaces(
            ctx,
            card_id,
            good,
            *amount,
            *rounds,
            *once_per_game,
            trigger_data,
        )?,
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
        CardEffect::OnPlayGainInRounds {
            rounds,
            goods,
            points,
        } => handle_on_play_gain_in_rounds(ctx, rounds, goods, *points)?,
        CardEffect::StartRoundGainInRounds {
            rounds,
            goods,
            points,
        } => handle_start_round_gain_in_rounds(ctx, rounds, goods, *points)?,
        CardEffect::AfterWorkerGainInRounds {
            spaces,
            rounds,
            goods,
            points,
        } => handle_after_worker_gain_in_rounds(ctx, spaces, rounds, goods, *points, trigger_data)?,
        // B016 解体ハンマー (Mining Hammer): optional wood-0 stable
        // after each renovation, decided through a PendingDecision
        // (or declined when this dispatch cannot carry a decision).
        CardEffect::AfterRenovationBuildStable { free_stables } => {
            handle_after_renovation_build_stable(ctx, *free_stables, trigger_data, card_id)?
        }
        CardEffect::AfterRenovationExchangeImprovement { pairs } => {
            handle_after_renovation_exchange_improvement(ctx, pairs, trigger_data, card_id)?
        }
        CardEffect::AfterWorkerExchangeToSpace {
            spaces,
            give_good,
            give_amount,
            return_to_space_min_players,
            min_taken_native,
            receive_goods,
            receive_animal,
            receive_bonus_points,
        } => {
            let params = crate::card_events::worker::ExchangeToSpaceParams {
                spaces: spaces.clone(),
                give_good: *give_good,
                give_amount: *give_amount,
                return_to_space_min_players: *return_to_space_min_players,
                min_taken_native: *min_taken_native,
                receive_goods: receive_goods.clone(),
                receive_animal: *receive_animal,
                receive_bonus_points: *receive_bonus_points,
            };
            handle_after_worker_exchange_to_space(
                ctx,
                card_id,
                &params,
                trigger_data,
                player_count,
            )?
        }
        CardEffect::AfterWorkerTakeFromAccumulation {
            min_remaining,
            building_resources_only,
            amount,
        } => handle_after_worker_take_from_accumulation(
            ctx,
            card_id,
            *min_remaining,
            *building_resources_only,
            *amount,
            trigger_data,
            player_count,
        )?,
        CardEffect::AfterWorkerTakeFromPairedSpace {
            space_a,
            space_b,
            amount,
        } => handle_after_worker_take_from_paired_space(
            ctx,
            card_id,
            *space_a,
            *space_b,
            *amount,
            trigger_data,
            player_count,
        )?,
        CardEffect::AfterWorkerPlaceOnPairedSpaceForConsecutiveTurn {
            space_a,
            space_b,
            good,
            amount,
        } => handle_after_worker_place_on_paired_space_for_consecutive_turn(
            ctx,
            card_id,
            *space_a,
            *space_b,
            *good,
            *amount,
            trigger_data,
            player_count,
        )?,
        CardEffect::AfterWorkerPlaceGoodAndPlow {
            spaces,
            good,
            amount,
            plow_amount,
        } => handle_after_worker_place_good_and_plow(
            ctx,
            card_id,
            spaces,
            *good,
            *amount,
            *plow_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerReturnGoodAndPlayOccupation {
            spaces,
            good,
            amount,
            occupation_food_cost,
        } => handle_after_worker_return_good_and_play_occupation(
            ctx,
            card_id,
            spaces,
            *good,
            *amount,
            *occupation_food_cost,
            trigger_data,
        )?,
        CardEffect::AfterWorkerLeaveSingleAnimalForBonus { receive_goods } => {
            handle_after_worker_leave_single_animal_for_bonus(
                ctx,
                card_id,
                receive_goods,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerMoveFoodBetweenSpacesForAnimal {
            space_a,
            space_b,
            food_amount,
            receive_animal,
        } => handle_after_worker_move_food_between_spaces_for_animal(
            ctx,
            card_id,
            *space_a,
            *space_b,
            *food_amount,
            *receive_animal,
            trigger_data,
            player_count,
        )?,
        CardEffect::StartRoundTakeFromAccumulationThreshold { .. }
        | CardEffect::BeforeFinalHarvestTakeAllBoardBuildingResources
        | CardEffect::OnPlayAddAnimalToSpaceAndGainPerAnimal { .. } => EffectResult::Resolved,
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
        CardEffect::AfterHarvestBakeGain { amount } => {
            handle_after_harvest_bake_gain(ctx, player, *amount, trigger_data)?
        }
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
        // AfterAnyWorkerGain / AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::OnPlayGainIfPlayerCount {
            players,
            good,
            amount,
        } => {
            if player_count == *players {
                handle_on_play_gain(ctx, player, good, *amount)?
            } else {
                EffectResult::Resolved
            }
        }
        CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. }
        | CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterOtherPlayerWorkerOptionalExchange { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. } => {
            panic!(
                "{:?} should be handled in special dispatch, not generic phase resolution",
                effect
            )
        }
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
        CardEffect::HarvestStartGain { good, amount } => {
            handle_harvest_start_gain(ctx, good, *amount)?
        }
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
        CardEffect::StartRoundPlayOccupationIfLessonsUnderused { food_cost } => {
            handle_start_round_play_occupation_if_lessons_underused(
                ctx,
                player,
                *food_cost,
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
        // A019/A044/A047/B020/D043: place the payload(s) on the upcoming
        // round spaces and record them on the owner.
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
        // A019/B020 (+ A044/A047/D043): collect this card's own
        // deliveries for the round that just opened.
        CardEffect::StartRoundCollectOwnRoundSpace => {
            handle_start_round_collect_own_round_space(ctx, card_id)?
        }
        // Dormant: harvest-feeding effects are executed by the engine's
        // harvest step (harvest.rs), not via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. }
        | CardEffect::HarvestFeedingGainByHouse { .. }
        | CardEffect::HarvestExchange { .. } => EffectResult::Resolved,
        CardEffect::EndGameBonus { .. } | CardEffect::AllPlayerEndGameBonus { .. } => {
            // Scoring is handled separately in evaluation; no runtime effect.
            EffectResult::Resolved
        }
        CardEffect::AddCardField { .. } => handle_add_card_field(ctx, player, card_id, effect)?,
        CardEffect::SowOnCardField {
            card_field_name,
            good,
        } => handle_sow_on_card_field(ctx, player, card_field_name, *good)?,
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
        // C117 補助作業員 (Legworker): gain 1 wood when using an action space
        // orthogonally adjacent to a space where you already have a worker.
        // This triggers in the After phase when a worker is placed.
        // We need a new CardEffect variant or handle via PassiveRule.
        // The PassiveRule::OrthogonalAdjacentWood sets a flag; the actual gain
        // happens in dispatch_after_worker when checking used spaces.
        // On-play effects handled by apply_on_play_effects in the play path
        // for the legacy API; here the Before-phase scan resolves them for
        // the production path.
        CardEffect::OnPlayAddStoneToEmptyFields { good: _, amount } => {
            handle_on_play_add_stone_to_empty_fields(ctx, player, *amount)?
        }
        CardEffect::OnPlayChoiceGain { .. } => {
            // Resolved by the engine's PlayMinorChoice arm (choice index
            // is action data): keep the scan a no-op so plain PlayMinor
            // cannot double-resolve it.
            EffectResult::Resolved
        }
        CardEffect::PostPlayPassLeft => {
            // Zone move executed by the engine play arm, not here.
            EffectResult::Resolved
        }
        CardEffect::AnytimeExchange { .. } => {
            // Anytime free-action exchanges resolve via FreeAction::CardExchange.
            EffectResult::Resolved
        }
        // B-band ch01 remaining effects (B054/B117/B160)
        CardEffect::AfterSowGainPerStable { good, amount } => {
            handle_after_sow_gain_per_stable(ctx, good, *amount)?
        }
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
            good,
            than,
            gain,
            amount,
        } => handle_after_work_phase_gain_if_resource_greater_than(ctx, good, than, gain, *amount)?,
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
        // Round-start / preparation-phase cards (B070/B110/A096/B116/
        // B089/C103/E102) and the work-phase-start card (A076).
        CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => {
            handle_start_round_buy_crops_if_harvest_round(ctx, offers)?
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
        CardEffect::StartRoundGainIfReedBedReceivedReed { good, amount } => {
            handle_start_round_gain_if_reed_bed_received_reed(ctx, good, *amount)?
        }
        CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => {
            handle_start_round_build_stable_if_stone_house(ctx, *wood_cost)?
        }
        CardEffect::StartRoundChooseExchange { options } => {
            handle_start_round_choose_exchange(ctx, options)?
        }
        CardEffect::StartRoundBuyGoodForFamilyFood { options } => {
            handle_start_round_buy_good_for_family_food(ctx, options)?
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
        CardEffect::HomeGain { good, amount, .. } => {
            handle_on_play_gain(ctx, player, good, *amount)?
        }
        CardEffect::HomeGainPerCount {
            count_kind,
            good,
            amount,
            ..
        } => handle_home_gain_per_count(ctx, player, *count_kind, good, *amount, trigger_data)?,
        CardEffect::HomeGainPointsPerCount {
            count_kind, points, ..
        } => handle_home_gain_points_per_count(ctx, *count_kind, *points, trigger_data)?,
        CardEffect::SpecialBreed {
            grain,
            allow_field_grain,
        } => handle_special_breed(ctx, *grain, *allow_field_grain, trigger_data)?,
        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
            handle_after_fireplace_upgrade_gain(ctx, *wood, *vegetable, trigger_data)?
        }
        // Card counter effects
        CardEffect::OnPlayPlaceOnCard { good, amount } => {
            handle_on_play_place_on_card(ctx, player, card_id, good, *amount)?
        }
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
        CardEffect::OnPlayOccupationGainAllFromCard { good } => {
            handle_on_play_occupation_gain_all_from_card(ctx, player, card_id, good)?
        }
        CardEffect::StartRoundGainFromCard {
            good,
            amount,
            condition,
        } => handle_start_round_gain_from_card(ctx, player, card_id, good, *amount, *condition)?,
        CardEffect::FeedingPhaseGainFromCard { good } => {
            handle_feeding_phase_gain_from_card(ctx, player, card_id, good)?
        }
        CardEffect::AfterHarvestPlaceOnCard {
            good,
            amount,
            optional,
        } => handle_after_harvest_place_on_card(ctx, player, card_id, good, *amount, *optional)?,
        CardEffect::OnPlayPlaceFieldTilesOnCard { amount } => {
            handle_on_play_place_field_tiles_on_card(ctx, player, card_id, *amount)?
        }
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
        CardEffect::OnPlayPlaceFencesOnCard { amount } => {
            handle_on_play_place_fences_on_card(ctx, player, card_id, *amount)?
        }
        CardEffect::BuildFenceFreeFromCard { max } => {
            handle_build_fence_free_from_card(ctx, player, card_id, *max, trigger_data)?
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
        CardEffect::AfterCardPlayGainFromCard { .. } => EffectResult::Resolved,
        CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. } => EffectResult::Resolved,
        CardEffect::SpendResource {
            trigger: spec,
            options,
            optional,
        } => handle_spend_resource(ctx, card_id, spec, options, *optional, trigger_data)?,
        CardEffect::AfterWorkerChoice {
            spaces,
            options,
            optional,
        } => handle_after_worker_choice(ctx, card_id, spaces, options, *optional, trigger_data)?,
        CardEffect::OnPlayChoice { options, optional } => {
            handle_on_play_choice(ctx, card_id, options, *optional)?
        }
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
        CardEffect::BeforeCookingImprovementMoveFromCard { max } => {
            handle_before_cooking_improvement_move_from_card(
                ctx,
                player,
                card_id,
                *max,
                trigger_data,
            )?
        }
        CardEffect::AfterAnyImprovementPlaceOnCard { good, amount, .. } => {
            handle_after_any_improvement_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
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
        CardEffect::OnPlayFieldPhase => {
            crate::Game::yield_fields_now(ctx.player)?;
            crate::cards::harvest_field_rewards(ctx.card_set, ctx.player)?;
            let _ = crate::cards::harvest_field_stones(ctx.card_set, ctx.player);
            EffectResult::Resolved
        }
        CardEffect::OnPlayGrantAction { grant } => {
            ctx.player.pending_grants.push(crate::model::PendingGrant {
                card_id: card_id.to_string(),
                grant: *grant,
            });
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGrantAction {
            spaces,
            min_round,
            grant,
        } => {
            if ctx.round >= *min_round && trigger_data.space.is_some_and(|s| spaces.contains(&s)) {
                ctx.player.pending_grants.push(crate::model::PendingGrant {
                    card_id: card_id.to_string(),
                    grant: *grant,
                });
            }
            EffectResult::Resolved
        }
        CardEffect::AfterOtherPlayerWorkerGrantAction { .. }
        | CardEffect::HarvestStartOnceGrantAction { .. } => EffectResult::Resolved,
    })
}
