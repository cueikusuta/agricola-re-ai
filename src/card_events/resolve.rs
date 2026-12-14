//! Shared effect execution. Callers own eligibility, budgets and pause/resume state.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ResolutionRoute {
    PhaseScan,
    ChosenOrder,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_effect(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    all_players: &[Player],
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
        // B049 天秤: never fires via the generic phase scan;
        // dispatch_play's two after-play scans own it.
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
            EffectResult::Resolved
        }
        #[cfg(test)]
        CardEffect::PendingProbe { options } => {
            handle_pending_probe(ctx, player, card_id, options.clone(), trigger_data)?
        }
        #[cfg(test)]
        CardEffect::FieldGainedProbe { good } => handle_field_gained_probe(ctx, *good)?,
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
        // Restored stacked-branch on-play variants (PR #812 merge).
        CardEffect::OnPlayGainByRemainingRounds { good, rows } => {
            handle_on_play_gain_by_remaining_rounds(ctx, player, good, rows)?
        }
        CardEffect::OnPlayPlowUpToFields { fields, adjacent } => {
            handle_on_play_plow_up_to_fields(ctx, *fields, *adjacent)?
        }
        CardEffect::OnPlayGainPointsPerRemainingRound { points_per_round } => {
            handle_on_play_gain_points_per_remaining_round(ctx, *points_per_round, round_now)?
        }
        CardEffect::OnPlayGainIfRoundAtMost { good, amount, .. } => {
            handle_on_play_gain(ctx, player, good, *amount)?
        }
        CardEffect::OnPlayGainAnimalIfRoundAtMost { animal, amount, .. } => {
            handle_on_play_gain_animal(ctx, card_id, animal, *amount)?
        }
        CardEffect::OnPlayAddGoodToSingleGoodFields { amount } => {
            handle_on_play_add_good_to_single_good_fields(ctx, *amount)?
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
        CardEffect::AfterWorkerCumulativeSpace { card_id } => {
            handle_cumulative_space_card(ctx, card_id, trigger_data)?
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
        // A021 家族向け住宅
        CardEffect::AfterWorkerSpaceFamilyGrowth { space, food_amount } => {
            handle_after_worker_space_family_growth(ctx, space, *food_amount, trigger_data)?
        }
        // B092 靴下編み (restored with the stacked branch).
        CardEffect::AfterWorkerSpaceFamilyGrowthIfRoom { space, min_round } => {
            handle_after_worker_space_family_growth_if_room(ctx, space, *min_round, trigger_data)?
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
        // A073 農業用肥料 / C048 農園 (restored with the stacked branch).
        CardEffect::AfterWorkerSpaceGrantSow { n } => {
            handle_after_worker_space_grant_sow(ctx, *n, trigger_data)?
        }
        CardEffect::AfterWorkerSpaceGainIfUnusedUsed { good, amount } => {
            handle_after_worker_space_gain_if_unused_used(
                ctx,
                player,
                *good,
                *amount,
                trigger_data,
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
        // C021 石の心臓 (restored with the stacked branch).
        CardEffect::StartRoundFamilyGrowthIfRevealed { round_cards } => {
            handle_start_round_family_growth_if_revealed(ctx, round_cards, trigger_data)?
        }
        CardEffect::RoundEndPayFoodOrBegging { amount } => {
            handle_round_end_pay_food_or_begging(ctx, *amount, trigger_data)?
        }
        // C157/C159/D048/E168: round-start gains whose conditions the
        // handlers judge (see `effect_condition_holds`).
        CardEffect::StartRoundGainIfBuildingResourcesExceedAll {
            goods,
            min_distinct_types,
            good: gain,
            amount,
        } => handle_start_round_gain_if_building_resources_exceed_all(
            ctx,
            goods,
            *min_distinct_types,
            gain,
            *amount,
            all_players,
        )?,
        CardEffect::StartRoundGainAccumulationDifference {
            space_a,
            space_b,
            good: gain,
            amount,
        } => {
            handle_start_round_gain_accumulation_difference(ctx, *space_a, *space_b, gain, *amount)?
        }
        CardEffect::StartRoundGainIfHandOccupationsExceedImprovements { good: gain, amount } => {
            handle_start_round_gain_if_hand_occupations_exceed_improvements(ctx, gain, *amount)?
        }
        CardEffect::StartRoundGainAnimalPerEmptyRoom => {
            handle_start_round_gain_animal_per_empty_room(ctx)?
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
        CardEffect::AfterClayConstructionGain { good, amount } => {
            handle_after_clay_construction_gain(ctx, player, good, *amount, trigger_data)?
        }
        // D081 屋根梯子 (Roof Ladder): fixed 1-stone gain after each
        // renovation; unconditional once the condition holds.
        CardEffect::AfterRenovationGain { good, amount } => {
            handle_after_renovation_gain(ctx, good, *amount, trigger_data)?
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
        CardEffect::PersonOnAccumulationSpaceGain { good, amount } => {
            handle_person_on_accumulation_space_gain(ctx, good, *amount)?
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
        CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => {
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
        | CardEffect::HarvestFeedingOptionalExchange { .. } => EffectResult::Resolved,
        CardEffect::EndGameBonus { .. } => {
            // Scoring is handled separately in evaluation; no runtime effect.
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
    })
}

// ---------------------------------------------------------------------------
// Cumulative-space worker trigger cards and round-start gain cards
// (A103/A138/A142/A147/A160/B079/B146/B147/B166/C015/C164 + C157/C159/D048/E168).
// Ported from the pre-split monolith into the shared effect resolver.
// ---------------------------------------------------------------------------

fn handle_cumulative_space_card(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    let gain = |player: &mut Player, good: Good, amount: u32| -> Result<(), String> {
        let next = player
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        player.supply.set(good, next);
        Ok(())
    };
    let owner = ctx.card_owner;
    match card_id {
        "A103" if matches!(space, Space::Fishing | Space::TravelingPlayers) => {
            let count = accumulation_pre_count(ctx, space).unwrap_or(0);
            let reward = match count {
                1 => Some(Good::Vegetable),
                2 => Some(Good::Grain),
                3.. => Some(Good::Reed),
                _ => None,
            };
            if let Some(good) = reward {
                gain(ctx.player, good, 1)?;
            }
        }
        "A138" if space == Space::Fishing && ctx.player.supply.wood > 0 => {
            ctx.player.supply.pay(Good::Wood, 1)?;
            let family = u32::from(ctx.player.family) + u32::from(ctx.player.newborns);
            gain(ctx.player, Good::Food, family)?;
            gain(ctx.player, Good::Reed, 1)?;
        }
        "A147"
            if matches!(
                space,
                Space::SheepMarket | Space::PigMarket | Space::CattleMarket
            ) && ctx.player.supply.food > 0 =>
        {
            ctx.player.supply.pay(Good::Food, 1)?;
            let animal = match space {
                Space::SheepMarket => Animal::Sheep,
                Space::PigMarket => Animal::Boar,
                Space::CattleMarket => Animal::Cattle,
                _ => unreachable!(),
            };
            grant_card_animal(ctx.player, animal, 1, &ctx.card_set.definitions)?;
        }
        "B146"
            if matches!(
                space.accumulation().map(|(good, _)| good),
                Some(Good::Wood | Good::Clay | Good::Reed | Good::Stone)
            ) =>
        {
            let good = space.accumulation().expect("matched accumulation").0;
            let hand = ctx
                .cards
                .hands
                .get(owner)
                .ok_or("B146 owner hand missing")?;
            if let Some(discard_id) = hand.first().cloned() {
                crate::card_zones::discard_hand_card(ctx.cards, owner, &discard_id)
                    .map_err(|e| e.to_string())?;
                gain(ctx.player, good, 1)?;
            }
        }
        "B147"
            if matches!(space.accumulation().map(|(good, _)| good), Some(Good::Wood))
                && ctx.player.supply.grain > 0 =>
        {
            ctx.player.supply.pay(Good::Grain, 1)?;
            grant_card_animal(ctx.player, Animal::Boar, 1, &ctx.card_set.definitions)?;
        }
        "B166" if space == Space::GrainSeeds && ctx.player.supply.food > 0 => {
            ctx.player.supply.pay(Good::Food, 1)?;
            grant_card_animal(ctx.player, Animal::Cattle, 1, &ctx.card_set.definitions)?;
        }
        _ => {}
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn grant_card_animal(
    player: &mut Player,
    animal: Animal,
    amount: u32,
    definitions: &[crate::cards::CardDefinition],
) -> Result<(), String> {
    let plan = auto_animal_plan(player, animal, amount);
    crate::engine::place_animals(player, &plan, amount, definitions).map_err(|e| e.to_string())
}

pub(super) fn apply_cross_player_cumulative_card(
    players: &mut [Player],
    actor: usize,
    owner: usize,
    card_id: &str,
    space: Space,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    definitions: &[crate::cards::CardDefinition],
) -> Result<(), String> {
    let gain = |player: &mut Player, good: Good, amount: u32| -> Result<(), String> {
        let next = player
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        player.supply.set(good, next);
        Ok(())
    };
    match card_id {
        "A142"
            if space == Space::ReedBank
                && previous_accumulations
                    .and_then(|m| m.get(&space))
                    .copied()
                    .unwrap_or(0)
                    >= 2 =>
        {
            // The deterministic policy prefers the vegetable exchange when
            // affordable; otherwise it takes the free grain option.
            if players[owner].supply.food >= 2 {
                players[owner].supply.pay(Good::Food, 2)?;
                gain(&mut players[owner], Good::Vegetable, 1)?;
            } else {
                gain(&mut players[owner], Good::Grain, 1)?;
            }
        }
        "A160" if actor != owner && space == Space::TravelingPlayers => {
            gain(&mut players[owner], Good::Food, 1)?;
            gain(&mut players[owner], Good::Wood, 1)?;
            if players[owner].supply.food >= 2 {
                players[owner].supply.pay(Good::Food, 2)?;
                gain(&mut players[owner], Good::Vegetable, 1)?;
            }
        }
        "B079"
            if space
                .accumulation()
                .is_some_and(|(good, _)| good == Good::Stone)
                && previous_accumulations
                    .and_then(|m| m.get(&space))
                    .copied()
                    .unwrap_or(0)
                    >= 3 =>
        {
            gain(&mut players[owner], Good::Stone, 1)?;
        }
        "C164" if space == Space::PigMarket => {
            grant_card_animal(&mut players[owner], Animal::Sheep, 1, definitions)?;
        }
        _ => {}
    }
    Ok(())
}

// C157: gain when strictly more of at least `min_distinct_types` of the
// `goods` classes than EVERY other player (judged over `all_players`).
fn handle_start_round_gain_if_building_resources_exceed_all(
    ctx: &mut DispatchContext<'_>,
    goods: &[Good],
    min_distinct_types: u8,
    good: &Good,
    amount: u32,
    all_players: &[Player],
) -> Result<EffectResult, String> {
    let owner = ctx.player.id;
    let mut others = all_players.iter().filter(|other| other.id != owner);
    let Some(first_other) = others.next() else {
        return Ok(EffectResult::Resolved);
    };
    let mut rivals: Vec<u32> = goods.iter().map(|g| first_other.supply.get(*g)).collect();
    for other in others {
        for (index, g) in goods.iter().enumerate() {
            rivals[index] = rivals[index].max(other.supply.get(*g));
        }
    }
    let leading = goods
        .iter()
        .enumerate()
        .filter(|(index, g)| {
            let own = ctx.player.supply.get(**g);
            own > 0 && own > rivals[*index]
        })
        .count();
    if leading < usize::from(min_distinct_types) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("round-start resource comparison overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// C159: gain `amount * max(0, food_on(space_a) - food_on(space_b))`.
fn handle_start_round_gain_accumulation_difference(
    ctx: &mut DispatchContext<'_>,
    space_a: Space,
    space_b: Space,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let Some(accumulations) = ctx.accumulations.as_deref() else {
        return Ok(EffectResult::Resolved);
    };
    let higher = accumulations.get(&space_a).copied().unwrap_or(0);
    let lower = accumulations.get(&space_b).copied().unwrap_or(0);
    let difference = higher.saturating_sub(lower);
    if difference == 0 {
        return Ok(EffectResult::Resolved);
    }
    let bonus = difference
        .checked_mul(amount)
        .ok_or("round-start accumulation difference overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("round-start accumulation difference overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// D048: gain when the owner's HAND holds more occupations than minor
// improvements.
fn handle_start_round_gain_if_hand_occupations_exceed_improvements(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let owner = ctx.card_owner;
    let Some(hand) = ctx.cards.hands.get(owner) else {
        return Ok(EffectResult::Resolved);
    };
    let mut occupations = 0usize;
    let mut improvements = 0usize;
    for id in hand {
        match ctx.card_set.definition(id).map(|card| card.kind) {
            Some(crate::cards::CardKind::Occupation) => occupations += 1,
            Some(crate::cards::CardKind::MinorImprovement) => improvements += 1,
            None => {}
        }
    }
    if occupations <= improvements {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("round-start hand-count overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// E168: 1 animal per empty room of the current house material.
fn handle_start_round_gain_animal_per_empty_room(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    let animal = match ctx.player.house {
        crate::model::House::Wood => Animal::Sheep,
        crate::model::House::Clay => Animal::Boar,
        crate::model::House::Stone => Animal::Cattle,
    };
    let empty_rooms = ctx
        .player
        .rooms()
        .saturating_sub(usize::from(ctx.player.family));
    if empty_rooms == 0 {
        return Ok(EffectResult::Resolved);
    }
    let plan = auto_animal_plan(ctx.player, animal, empty_rooms as u32);
    crate::engine::place_animals(
        ctx.player,
        &plan,
        empty_rooms as u32,
        &ctx.card_set.definitions,
    )
    .map_err(|e| format!("round-start animal placement failed: {e}"))?;
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    Ok(EffectResult::Resolved)
}
// A135 家畜官 (Animal Reeve) and its printed siblings: one cumulative tier
// table of goods for complete rounds that have not started yet
// (`cards::remaining_rounds`). Only the highest reached threshold applies
// (rows never stack); 0 is granted when below every threshold.
fn handle_on_play_gain_by_remaining_rounds(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    rows: &[(u8, u32)],
) -> Result<EffectResult, String> {
    let remaining = crate::cards::remaining_rounds(ctx.round);
    let amount = crate::cards::remaining_rounds_gain(rows, remaining);
    if amount == 0 {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

/// C008 植物性肥料 (Plant Fertilizer): on play, every field of the owner that
/// holds exactly one good immediately gets one more good of the SAME type
/// (BGA spec `add_good_to_single_good_fields`, `same_type: true`).
///
/// Scope decisions (recorded because the printed card leaves them to the
/// rules): a field "holds exactly one good" when it carries a crop whose
/// standing goods count is exactly 1 (`Tile::Field { crop: Some(_),
/// remaining: 1 }`); fallow fields (`crop: None`) and fields holding 2+ goods
/// are never touched. The added good is the field's own crop, so the tile's
/// `remaining` counter rises by `amount` (the engine's per-field goods
/// counter, the same one sowing writes and harvesting consumes). The owner's
/// own farm is the only state read, so no player decision is needed and the
/// hand-less `cards::apply_on_play_effects` projection applies the identical
/// arithmetic.
fn handle_on_play_add_good_to_single_good_fields(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
) -> Result<EffectResult, String> {
    add_good_to_single_good_fields(&mut ctx.player.farm, amount)?;
    Ok(EffectResult::Resolved)
}

/// B092 靴下編み (Little Stick Knitter): from `min_round` on, every use of
/// `space` (the Sheep Market accumulation space) grows the family when an
/// empty housing slot exists. Printed text: 「ラウンド5から、累積スペース
/// 「羊市場」を使うたびに、追加で「住む場所があれば家族を増やす」アクションを
/// 得る。」 The effect is not optional, so the growth is applied without a
/// decision. The "additional action" places no person, and the growth uses the
/// same `Player::grow_family(true)` mutation as the Build Rooms growth (five
/// person cap, rooms + B010 housing + A085 Homekeeper capacity).
///
/// `round` is the game round captured by `DispatchContext`; `min_round` is the
/// printed round gate. The scan already filters both, and the handler repeats
/// them so a direct call can never grow the family out of window.
fn handle_after_worker_space_family_growth_if_room(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    min_round: u8,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.round < min_round {
        return Ok(EffectResult::Resolved);
    }
    // `grow_family(true)` rejects the family cap and a missing empty room;
    // B092 prints no fallback benefit, so a rejected growth grants nothing.
    ctx.player.grow_family(true)?;
    Ok(EffectResult::Resolved)
}

/// C021 石の心臓 (Heart of Stone): when the round card revealed at THIS round
/// start is a stone-quarry space (`round_cards` lists the printed West/East
/// Quarry), the owner immediately grows the family if an empty housing slot
/// exists — no person is placed. Printed text: 「累積スペース「石切り場」が
/// 公開されるたび、あなたの家に空き部屋がある場合すぐに、人物を配置せずに
/// 「家族を増やす」アクションを行うことができる。」
///
/// Only `revealed_round_cards.last()` is inspected: `Game::start_round` pushes
/// exactly this round's card last, so a quarry revealed before C021 was played
/// (or in a round where the owner had no free room) can never fire late. Like
/// B092 the printed effect is not optional, so no decision is raised, and the
/// growth is `Player::grow_family(true)`.
fn handle_start_round_family_growth_if_revealed(
    ctx: &mut DispatchContext<'_>,
    round_cards: &[crate::model::RoundCard],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::RoundStart {
        return Ok(EffectResult::Resolved);
    }
    let Some(revealed) = trigger.revealed_round_cards.last() else {
        return Ok(EffectResult::Resolved);
    };
    if !round_cards.contains(revealed) {
        return Ok(EffectResult::Resolved);
    }
    // `grow_family(true)` enforces the family cap and the empty-room gate;
    // C021 prints no fallback benefit, so a rejected growth grants nothing.
    ctx.player.grow_family(true)?;
    Ok(EffectResult::Resolved)
}

// A073 農業用肥料: 同一アクションで未使用→使用済みになった農場マスが
// n 以上なら、オーナーの granted-action ストアに "sow" を 1 つ追加する。
// pending decision にはせず、後続の手番で free action として実行する。
// 付与条件は can_sow（空の畑と穀物/野菜在庫）を満たす場合のみ。
fn handle_after_worker_space_grant_sow(
    ctx: &mut DispatchContext<'_>,
    _n: usize,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // can_sow ゲートを満たす場合のみ付与する（headless 適用のため pause しない）。
    if !crate::engine::can_sow(ctx.player) {
        return Ok(EffectResult::Resolved);
    }
    ctx.player
        .granted_actions
        .push(crate::model::GrantedAction {
            kind: "sow".to_string(),
            source_card: "A073".to_string(),
        });
    Ok(EffectResult::Resolved)
}

// C048 農園: 未使用農場スペースを使用した各アクション後に food 1。
fn handle_after_worker_space_gain_if_unused_used(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    ctx.player.supply.gain(good, amount);
    Ok(EffectResult::Resolved)
}

fn handle_person_on_accumulation_space_gain(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let Some(occupants) = ctx.space_occupant_players else {
        return Ok(EffectResult::Resolved);
    };
    let owner = ctx.card_owner;
    let people = occupants
        .iter()
        .filter(|(space, _)| {
            space.accumulation().is_some()
                || matches!(
                    space,
                    Space::SheepMarket | Space::PigMarket | Space::CattleMarket
                )
        })
        .map(|(_, occupants)| {
            occupants
                .iter()
                .filter(|&&occupant| occupant == owner)
                .count() as u32
        })
        .sum::<u32>();
    let gained = amount.checked_mul(people).ok_or("card resource overflow")?;
    ctx.player.supply.gain(*good, gained);
    Ok(EffectResult::Resolved)
}

#[allow(clippy::too_many_arguments)]
fn handle_bake_bread_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
    bonus_points: i32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // An unaffordable optional exchange is simply unavailable: no pause and no
    // partial payment. The typed decision carries every parameter so resuming
    // never has to trust mutable card/context data.
    if ctx.player.supply.get(*give) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "bake_bread_optional_exchange",
        "site": trigger.site,
    });
    let kind = match trigger.site {
        EventKind::BeforeBakeBread => PendingKind::BeforeBakeBreadOptionalExchange {
            source_card: card_id.to_owned(),
            give: *give,
            give_amount,
            receive: *receive,
            receive_amount,
            bonus_points,
        },
        EventKind::AfterBakeBread => PendingKind::AfterBakeBreadOptionalExchange {
            source_card: card_id.to_owned(),
            give: *give,
            give_amount,
            receive: *receive,
            receive_amount,
            bonus_points,
        },
        _ => return Ok(EffectResult::Resolved),
    };
    Ok(EffectResult::Pending(PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        context,
    )))
}

// A020 畝立て鋤 (Double-Turn Plow): plow UP TO `fields` fields,
// stopping when no legal cell remains (「畑2つまで耕せる」). The
// exact-placement sibling (`auto_plow_fields`) fails instead when the
// farm runs out of legal cells; this card's printed "up to" keeps the
// play alive.
fn handle_on_play_plow_up_to_fields(
    ctx: &mut DispatchContext<'_>,
    fields: u32,
    adjacent: bool,
) -> Result<EffectResult, String> {
    crate::engine::auto_plow_up_to_fields(ctx.player, fields, adjacent)?;
    Ok(EffectResult::Resolved)
}

// A033 新しい土地 (Big Country) / B033 暖炉 (Mantlepiece): on play, gain
// `points_per_round` bonus points per complete round that has not started yet
// (`cards::remaining_rounds(round) = 14 - round`; current round excluded).
// Points accumulate in `Player::bonus_points` (B132 precedent) and count at
// final scoring; printed card points stay in `card_points`.
fn handle_on_play_gain_points_per_remaining_round(
    ctx: &mut DispatchContext<'_>,
    points_per_round: u32,
    round: u8,
) -> Result<EffectResult, String> {
    let remaining_rounds = crate::cards::remaining_rounds(round);
    let gain = points_per_round
        .checked_mul(u32::from(remaining_rounds))
        .ok_or("bonus points overflow")?;
    let p = &mut ctx.player;
    let next = p
        .bonus_points
        .checked_add(i32::try_from(gain).map_err(|_| "bonus points overflow")?)
        .ok_or("bonus points overflow")?;
    p.bonus_points = next;
    Ok(EffectResult::Resolved)
}

// A054 信用貸し (Credit): at the end of each round WITHOUT a harvest,
// pay `amount` food or take one begging marker when the stock cannot
// cover it (spec `otherwise: begging_marker`; the payment is forced, so
// no decision is needed and the round-end dispatcher resolves it, the
// same greedy rule every round-boundary effect uses). The condition
// scan already gated the site to `EventKind::RoundEnd` + a non-harvest
// round; re-checked here for chosen-order executor parity.
fn handle_round_end_pay_food_or_begging(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    if p.supply.food >= amount {
        p.supply.pay(Good::Food, amount)?;
    } else {
        p.begging += 1;
    }
    Ok(EffectResult::Resolved)
}
