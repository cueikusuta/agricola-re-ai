use super::*;

// Check if a space is a sow action space.
fn is_sow_space(space: Option<Space>) -> bool {
    matches!(
        space,
        Some(
            Space::GrainSeeds
                | Space::VegetableSeeds
                | Space::GrainUtilization
                | Space::Cultivation
                | Space::Farmland
        )
    )
}

// Check if the sow detail represents an unconditional sow action.
// For pure sow spaces (GrainSeeds, VegetableSeeds, Cultivation, Farmland),
// any sow detail qualifies. For GrainUtilization, it must have plantings
// and no bake component.
fn is_unconditional_sow(detail: Option<&Detail>) -> bool {
    use crate::engine::Detail;
    match detail {
        Some(Detail::Sow { plantings, bake }) => !plantings.is_empty() && *bake == 0,
        Some(Detail::SowDetailed { plantings, baking }) => {
            !plantings.is_empty() && baking.is_empty()
        }
        Some(Detail::Cultivate { plantings, .. } | Detail::CultivateTwo { plantings, .. }) => {
            !plantings.is_empty()
        }
        Some(Detail::Plow { .. }) => false, // Plow only, no sow
        _ => false,                         // Other details or None
    }
}

// A068 アスパラガスの贈り物: the printed "build a number of fences" count is
/// Number of fences newly placed during the triggering work action, computed as
/// a pre-action snapshot difference (`D-1` / `D-7` in
/// `docs/vocab-design/fence-stable-livestock-six-cards.md`).
///
/// Fails closed (`None`) when `trigger.site != EventKind::WorkerPlaced` or when
/// `trigger.previous_player` is absent.
pub fn fences_built_this_event(trigger: &PhaseTriggerData, player: &Player) -> Option<usize> {
    if trigger.site != EventKind::WorkerPlaced {
        return None;
    }
    let previous = trigger.previous_player.as_ref()?;
    Some(player.fences.len().saturating_sub(previous.fences.len()))
}

/// Pastures newly created during the triggering work action (`D-2` in
/// `docs/vocab-design/fence-stable-livestock-six-cards.md`).
///
/// A pasture is considered newly created iff none of its cells belonged to any
/// pasture in `previous_player` (excluding splits and extensions of existing
/// pastures). Fails closed (empty `Vec`) on non-`WorkerPlaced` sites or missing
/// pre-action snapshots.
pub fn new_pastures<'a>(
    trigger: &PhaseTriggerData,
    player: &'a Player,
) -> Vec<&'a crate::model::Pasture> {
    if trigger.site != EventKind::WorkerPlaced {
        return Vec::new();
    }
    let Some(previous) = trigger.previous_player.as_ref() else {
        return Vec::new();
    };
    let prev_cells: std::collections::BTreeSet<usize> = previous
        .pastures
        .iter()
        .flat_map(|p| p.cells.iter().copied())
        .collect();
    player
        .pastures
        .iter()
        .filter(|p| !p.cells.is_empty() && p.cells.iter().all(|cell| !prev_cells.contains(cell)))
        .collect()
}

/// Predicate `new_pasture_created{min_spaces}` (`D-2` / `D-7`): returns `true`
/// iff at least one newly created pasture spans at least `min_spaces` cells.
pub fn new_pasture_created(trigger: &PhaseTriggerData, player: &Player, min_spaces: usize) -> bool {
    new_pastures(trigger, player)
        .into_iter()
        .any(|pasture| pasture.cells.len() >= min_spaces)
}

/// Number of rooms newly built during the triggering work action (`D-3` / `D-7`).
/// Fails closed (`0`) on non-`WorkerPlaced` sites or missing pre-action snapshots.
pub fn rooms_built_this_turn(trigger: &PhaseTriggerData, player: &Player) -> usize {
    if trigger.site != EventKind::WorkerPlaced {
        return 0;
    }
    let Some(previous) = trigger.previous_player.as_ref() else {
        return 0;
    };
    player.rooms().saturating_sub(previous.rooms())
}

/// Number of farm stables newly built during the triggering work action (`D-3` / `D-7`).
/// Counts actual farm stables (`occupied_stables`), excluding future-round
/// reservations. Fails closed (`0`) on non-`WorkerPlaced` sites or missing
/// pre-action snapshots.
pub fn stables_built_this_turn(trigger: &PhaseTriggerData, player: &Player) -> usize {
    if trigger.site != EventKind::WorkerPlaced {
        return 0;
    }
    let Some(previous) = trigger.previous_player.as_ref() else {
        return 0;
    };
    player
        .occupied_stables()
        .saturating_sub(previous.occupied_stables())
}

// the number built by THIS fence-building action, not the standing fence
// total. `PhaseTriggerData::previous_player` is the pre-action snapshot the
// post-work dispatcher threads through the engine, so the built count is a
// fence-set difference. Callers that cannot carry a snapshot keep the legacy
// standing-count fallback so direct dispatcher probes stay meaningful.
pub(super) fn a068_fence_count_reaches_round(
    trigger: &PhaseTriggerData,
    player: &Player,
    round: u8,
) -> bool {
    match fences_built_this_event(trigger, player) {
        Some(built) => built > 0 && usize::from(round) <= built,
        None => false,
    }
}

// D089 厩番 (Stablehand): returns true when THIS worker action actually built
// at least 1 new fence, measured against the pre-action player snapshot.
pub(super) fn built_fences_in_action(trigger: &PhaseTriggerData, player: &Player) -> bool {
    match trigger.previous_player.as_ref() {
        Some(previous) => player.fences.len() > previous.fences.len(),
        None => false,
    }
}

/// Only the owner who already had this effect may exchange after building.
pub(super) fn can_offer_fence_build_exchange(
    trigger: &PhaseTriggerData,
    player: &Player,
    card_id: &str,
    wood_cost: u32,
    fence_cost: u32,
) -> bool {
    trigger.site == EventKind::WorkerPlaced
        && trigger.space.is_some()
        && built_fences_in_action(trigger, player)
        && trigger
            .previous_player
            .as_ref()
            .is_some_and(|before| before.played_cards.iter().any(|id| id == card_id))
        && player.supply.wood >= wood_cost
        && player.fence_materials_remaining() >= fence_cost
}

// Round-card (Stage) reveal bookkeeping shared by the before/after-worker
// round-card predicates. `revealed[i]` is the card revealed in round `i + 1`.
pub(super) fn space_is_revealed_in(
    trigger: &PhaseTriggerData,
    space: Space,
    rounds: &[u8],
) -> bool {
    rounds.iter().any(|&round| {
        round >= 1
            && trigger
                .revealed_round_cards
                .get((round - 1) as usize)
                .is_some_and(|card| Space::from(*card) == space)
    })
}

pub(super) fn used_space_is_revealed_in(trigger: &PhaseTriggerData, rounds: &[u8]) -> bool {
    match trigger.space {
        Some(space) => space_is_revealed_in(trigger, space, rounds),
        None => false,
    }
}

pub(super) fn used_space_is_most_recent_round_card(trigger: &PhaseTriggerData) -> bool {
    match (trigger.space, trigger.revealed_round_cards.last()) {
        (Some(space), Some(latest)) => space == Space::from(*latest),
        _ => false,
    }
}

/// B112 サイロ番: the card revealed immediately before the most recent
/// completed harvest. Harvests end rounds 4/7/9/11/13/14, so the trigger card
/// is revealed in rounds 4/7/9/11/13 (round 14 is the final harvest and is
/// never "completed" while the game is still running). `round` is the round
/// the action is played in; no completed harvest (round <= 4) means no
/// trigger.
pub(super) fn pre_harvest_revealed_round(round: u8) -> Option<u8> {
    crate::model::HARVEST_ROUNDS
        .iter()
        .rev()
        .find(|&&h| h < round)
        .copied()
}

pub(super) fn used_space_is_pre_harvest_revealed_card(
    trigger: &PhaseTriggerData,
    round: u8,
) -> bool {
    match (trigger.space, pre_harvest_revealed_round(round)) {
        (Some(space), Some(h)) => space_is_revealed_in(trigger, space, &[h]),
        _ => false,
    }
}

// A legal market placement accounts for each animal taken from this stack.
// The pre-placement count excludes a later bonus animal from another card.
pub(super) fn special_food_points(
    ctx: &DispatchContext<'_>,
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> u32 {
    if trigger.site != EventKind::WorkerPlaced
        || !trigger.all_accumulated_animals_accommodated
        || ctx.card_owner != ctx.actor
        || ctx.card_uses_game.get(card_id).copied().unwrap_or(0) != 0
    {
        return 0;
    }
    let Some(space) = trigger.space else {
        return 0;
    };
    ctx.previous_animal_accumulations
        .and_then(|before| before.get(&space))
        .copied()
        .unwrap_or(0)
}

// Check if an effect's trigger condition holds, without consuming budget or card uses.
// This is the "condition evaluation first" pass (EventTrigger integration / Issue #270).
// Only effects whose condition holds proceed to budget/use consumption and execution.
pub(super) fn effect_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    ctx: &DispatchContext<'_>,
    card_id: &str,
    player_count: usize,
) -> bool {
    let player = &*ctx.player;
    let previous_accumulations = ctx.previous_accumulations;
    let used_spaces = ctx.used_spaces;
    let round = ctx.round;
    match effect {
        CardEffect::AfterWorkerGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainBundle { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|space| spaces.contains(&space))
        }
        CardEffect::AfterWorkerGainPerNewAnimal { spaces, animal, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|prev| player.animal_count(*animal) > prev.animal_count(*animal))
        }
        CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::BeforeWorkerGainIfRevealedInRounds { rounds, .. }
        | CardEffect::AfterWorkerGainIfRevealedInRounds { rounds, .. } => {
            trigger.site == EventKind::WorkerPlaced && used_space_is_revealed_in(trigger, rounds)
        }
        CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && used_space_is_pre_harvest_revealed_card(trigger, round)
        }
        CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
        | CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. } => {
            trigger.site == EventKind::WorkerPlaced && used_space_is_most_recent_round_card(trigger)
        }
        CardEffect::AfterWorkerRoundGatedGain { rule } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(rule.trigger_space)
                && rule.card_id == card_id
        }
        CardEffect::AfterWorkerChoiceGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainIfUsed {
            space,
            required_space,
            ..
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && used_spaces.contains(required_space)
        }
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|space| {
                    space.accumulation().is_some_and(|(trigger_good, _)| {
                        player.work_phase_used_spaces.iter().any(|prior| {
                            prior
                                .accumulation()
                                .is_some_and(|(prior_good, _)| prior_good == trigger_good)
                        })
                    })
                })
        }
        // A140 ショベル運搬人: fires on the owner's own use of either clay
        // accumulation space; the amount is read from accumulations in the
        // handler, so the condition only gates the site and space.
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A137 川辺の羊飼い: fires on the owner's own use of either paired
        // space; whether the other space actually holds an item (and the
        // optional owner decision) is decided in the handler.
        CardEffect::AfterWorkerOptionalTakeOtherAccumulation {
            sheep_market,
            reed_bank,
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger
                    .space
                    .is_some_and(|space| space == *sheep_market || space == *reed_bank)
        }
        CardEffect::AfterWorkerOptionalBundleGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // AfterAnyWorkerGain and AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // Return false here to prevent double-triggering.
        CardEffect::BeforeWorkerGainIfAccumulatedWood { .. } => false,
        CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGain { .. } => false,
        CardEffect::AfterAnyWorkerOthersGain { .. } => false,
        CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterOwnFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. } => false,
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => false,
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::HarvestStartGainIfFields { .. }
        | CardEffect::HarvestStartGain { .. }
        | CardEffect::HarvestStartGainAnimalByFencedStables => {
            trigger.site == EventKind::Harvest
        }
        CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. } => false,
        CardEffect::StartRoundGain { house, rooms, .. } => {
            trigger.site == EventKind::RoundStart && {
                let house_ok = house.is_none_or(|h| player.house == h);
                let rooms_ok = rooms.is_none_or(|r| player.rooms() == usize::from(r));
                house_ok && rooms_ok
            }
        }
        CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => {
            trigger.site == EventKind::RoundStart && player.supply.food >= u32::from(round)
        }
        // E111 世捨て人: the no-minor-improvements condition needs card
        // definitions, so the scan reports it as triggerable and the
        // handler performs the check.
        CardEffect::StartRoundGainIfNoMinorPlayed { .. } => trigger.site == EventKind::RoundStart,
        // B114 子なし (family exactly N + rooms >= M), A157 ボヘミアン (Lessons
        // occupants), A049 営巣地 (accumulation grew), C067 ミネラルフィーダー
        // (non-harvest round + pasture animals): the conditions are judged
        // inside the handlers (E111/C111 pattern), so the scan only gates the
        // site.
        CardEffect::StartRoundGainIfFamilyAndRooms { .. } => trigger.site == EventKind::RoundStart,
        CardEffect::StartRoundGainIfLessonsOccupants { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfAccumulationGrew { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfAccumulationAtLeast { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => trigger.site == EventKind::Harvest,
        // D065 麦ふるい: the grain-harvested threshold needs farm state, so the
        // scan reports the effect as triggerable and the handler counts the
        // growing grain fields (the pre-harvest equal of this phase's grain).
        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => {
            trigger.site == EventKind::Harvest
        }
        // C116 調度品職員 fires only from dispatch_play's dedicated after-play
        // scan, never from the generic phase scan.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => false,
        // EndGameBonus is scored at game end only; never triggers during the game.
        CardEffect::EndGameBonus { .. } => false,
        // E136 all-player bonus is scoring-only (standings_with_cards).
        CardEffect::AllPlayerEndGameBonus { .. } => false,
        // A109 小商人 fires only from dispatch_play's dedicated after-play scan
        // for improvements.
        CardEffect::AfterImprovementPlayedGain { .. } => false,
        // C068 書棚 fires only from dispatch_play's dedicated after-play
        // scan, never from the generic phase scan.
        CardEffect::AfterOccupationGain { .. } => false,
        CardEffect::AfterOccupationBuildStableAtCounts { .. } => false,
        // B049 天秤 fires only from dispatch_play's two dedicated after-play
        // scans (the occupation scan and the improvement scan), never from
        // the generic phase scan.
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => false,
        // B071 収穫小屋 fires only from dispatch_play's dedicated handler
        // (needs round and card set), never from the generic phase scan.
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => true,
        CardEffect::OnPlayGainChoice { .. } | CardEffect::AdditionalPlayCostInRounds { .. } | CardEffect::PlayCostPerFamilyMember { .. } => false,
        CardEffect::OnPlayPlowUpTo { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::AfterRoomBuildGain { house, .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|previous| rooms_built_of_material(previous, player, *house) > 0)
        }
        CardEffect::AfterClayConstructionGain { .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    (prev.house == House::Clay && player.rooms() > prev.rooms())
                        || (prev.house == House::Clay && player.house == House::Stone)
                })
        }
        // D081 屋根梯子 / B016 解体ハンマー: a renovation is the clay
        // construction event that moved the house off its previous material
        // (Wood -> Clay or Clay -> Stone; `engine::renovate` is the only
        // writer of `Player::house`). The identification reuses the same
        // existing inputs as the legacy family above (the trigger site plus
        // the pre-action snapshot); no new event kind or event field is
        // added. Adding rooms to a clay house and the first wooden house are
        // NOT renovations, so neither fires these cards.
        CardEffect::AfterRenovationGain { .. } | CardEffect::AfterRenovationBuildStable { .. } => {
            renovation_qualifies(player, trigger)
        }
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
            min_round,
            max_round,
            ..
        } => {
            renovation_qualifies(player, trigger)
                && player.house == crate::model::House::Stone
                && (*min_round..=*max_round).contains(&round)
        }
        CardEffect::AfterRenovationPlaceOnRoundSpaces { .. } => {
            let schedules_on_play = ctx.card_set.definition(card_id).is_some_and(|definition|
                definition.effects.iter().any(|effect| matches!(effect, CardEffect::OnPlayScheduleNonWoodHouse { .. })));
            renovation_qualifies(player, trigger) && player.house != House::Wood
                && (!schedules_on_play || trigger.previous_player.as_ref().is_some_and(|prev| prev.house == House::Wood))
        }
        CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. } => {
            renovation_qualifies(player, trigger) && player.house != House::Wood
        }
        CardEffect::OnPlayScheduleNonWoodHouse { .. } => {
            trigger.site == EventKind::CardPlayed && player.house != House::Wood
        }
        CardEffect::AfterFireplaceUpgradeGain { .. } => {
            fireplace_upgrade_qualifies(player, trigger)
        }
        CardEffect::AfterRenovationInRounds { rounds, house, .. } => {
            renovation_qualifies(player, trigger)
                && rounds.matches(round)
                && house.is_none_or(|h| player.house == h)
        }
        CardEffect::OnPlayGainInRounds { rounds, .. } => {
            trigger.site == EventKind::CardPlayed && rounds.matches(round)
        }
        CardEffect::StartRoundGainInRounds { rounds, .. } => {
            trigger.site == EventKind::RoundStart && rounds.matches(round)
        }
        CardEffect::AfterWorkerGainInRounds { spaces, rounds, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && rounds.matches(round)
                && (spaces.is_empty() || trigger.space.is_some_and(|s| spaces.contains(&s)))
        }
        CardEffect::AfterHarvestBakeGain { .. } => trigger.site == EventKind::Bake && trigger.baked,
        // D066/C061 optional bake-bread exchanges: own before/after sites.
        CardEffect::BeforeBakeBreadOptionalExchange { .. } => {
            trigger.site == EventKind::BeforeBakeBread && trigger.baked
        }
        CardEffect::AfterBakeBreadOptionalExchange { .. } => {
            trigger.site == EventKind::AfterBakeBread && trigger.baked
        }
        CardEffect::HarvestFieldGain { .. } => trigger.site == EventKind::Harvest,
        // A107 待ち構え / A163 熟練建築家: the ordinal tier and the matcher
        // live in the handler (the scan cannot see the ordinal), so the
        // condition gates the worker-placement site only.
        CardEffect::AfterWorkerOrdinalAccumulationGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
        }
        // A non-matching space or tier must not enter trigger ordering.
        CardEffect::AfterWorkerAccumulationCountGain { matcher, mode, tiers, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|space|
                    accumulation_count_gains(ctx, space, *matcher, *mode, tiers).is_some())
        }
        // D110 must enter the trigger list only when its exact (pre-work)
        // tier matches; a non-event must not spend budget or ask for order.
        CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.zip(previous_accumulations).is_some_and(|(space, prior)|
                    tiers.iter().any(|tier| tier.matches(space, prior)))
        }
        // B161 軟弱者: the unused-accumulation existence check runs in the
        // handler (it needs the whole pre-placement snapshot).
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
        }
        CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. } => false,
        // D164 ペット育成人: the no-animals-at-home check runs in the handler.
        CardEffect::AfterWorkerGainAnimalIfHomeEmpty { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // C058 木彫: the owner's own post-action stock is read in the handler.
        CardEffect::AfterWorkerGainIfStockAtMost { .. } => trigger.site == EventKind::WorkerPlaced,
        // E059 刃付き櫛 / E067 穀物袋: fixed spaces, counts read in the handler.
        CardEffect::AfterWorkerGainPerMarketAnimal { space, .. }
        | CardEffect::AfterWorkerGainPerBakingImprovement { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
        | CardEffect::BeforeBakeOptionalExchange { .. } => {
            trigger.site == EventKind::BeforeBakeBread && trigger.baked
        }
        CardEffect::AfterSowGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && is_sow_space(trigger.space)
                && is_unconditional_sow(trigger.sow_detail.as_ref())
        }
        // Ordinary and reserved sow actions have a work-space dispatch of
        // their own. Only space-free grants such as D003 need the payload.
        CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. }
            if trigger.site == EventKind::AfterSow =>
        {
            player.last_sow_payload.as_ref().is_some_and(|sow| {
                sow.action_space.is_none() && sow.distinct_crop_types > 0
            })
        }
        CardEffect::AfterSowGainPerDistinctCrop { .. }
        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && is_sow_space(trigger.space)
                && trigger.sow_detail.is_some()
        }
        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => {
            trigger.site == EventKind::Harvest
        }
        // AfterHarvestGain/IfAtLeast are "at the end of each harvest" cards
        // (A145/C066): they fire from dispatch_after_harvest_complete at the
        // harvest tail, NOT from the field-phase trigger. On EventKind::Harvest
        // (fired before the fields yield) they must stay dormant — that early
        // firing was review finding (a) of PR #385. Additionally, they must only
        // fire during actual harvest rounds (4, 7, 9, 11, 13, 14).
        CardEffect::AfterHarvestGain { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        CardEffect::AfterHarvestGainIfAtLeast { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        // E099 無関心な親 (Uncaring Parents): bonus points at the end of each
        // harvest while the owner lives in the `house` material (printed:
        // stone). Same harvest-tail gating as A145/C066 — only the
        // AfterHarvestComplete site during actual harvest rounds
        // (4, 7, 9, 11, 13, 14), never the field-phase EventKind::Harvest
        // scan (early firing was PR #385 review finding (a)).
        CardEffect::AfterHarvestGainPointsIfHouse { house, .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
                && player.house == *house
        }
        CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        // C113 冬場の管理人: "at the end of each harvest" — fires only from
        // the harvest-tail dispatch during actual harvest rounds, exactly
        // like the A145/C066 family above.
        CardEffect::AfterHarvestOptionalExchange { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        // The A118 exchange is executed plan-driven by the engine's field
        // phase (FeedingPlan::a118_wood_buys, capped at 2). The dispatcher
        // scan stays dormant: a harvest-created PendingDecision has no
        // resolution window (start_round rejects a carried pending), which
        // bricked every A118-holder harvest — review finding (c) of PR #385.
        CardEffect::HarvestFieldOptionalExchange { .. } => false,
        CardEffect::OnPlayGain { .. } => true,
        CardEffect::AnimalHolding { .. } => true,
        CardEffect::OnPlayGainPerStored { .. } => true,
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => true,
        // Zero points is a non-trigger, not a use of the CardPlayed effect.
        CardEffect::OnPlayFirstOccupationImprovementBonus => {
            trigger.site == EventKind::CardPlayed
                && crate::cards::first_occupation_improvement_bonus(ctx.card_set, player, card_id) > 0
        }
        CardEffect::OnPlayUnstartedStageBonus => {
            trigger.site == EventKind::CardPlayed && crate::cards::unstarted_stage_bonus(round) > 0
        }
        CardEffect::OnPlayPayAnimal { .. }
        | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
        | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        CardEffect::OnPlayGainPerCount { .. } => true,
        CardEffect::OnPlayGainAmountEqualRound { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainIfPlayerCount { players, .. } => {
            trigger.site == EventKind::CardPlayed && usize::from(*players) == player_count
        }
        CardEffect::OnPlayGainEachOtherPlayer { .. } => false,
        // D007 三つ又の矛: the round table is resolved here, not in the handler,
        // so exactly one table entry (the current round's) is ever triggerable
        // and the other three rounds grant nothing. The round is public engine
        // state; no hidden information is consulted.
        CardEffect::OnPlayGainIfRound {
            round: effect_round,
            ..
        } => trigger.site == EventKind::CardPlayed && *effect_round == round,
        CardEffect::OnPlayGainIfHouse { house, rooms, .. } => {
            player.house == *house && player.rooms() == usize::from(*rooms)
        }
        // B073 贈り物かご: only the table row matching the owner's current
        // room count exactly resolves; rows for other room counts grant
        // nothing (no double grant, no rounding).
        CardEffect::OnPlayGainIfRoomCount { rooms, .. } => player.rooms() == usize::from(*rooms),
        // C161 芋掘り: fires when the owner's empty (unplanted, stone-free) field
        // tile count meets at least one threshold tier.
        CardEffect::OnPlayGainByEmptyFields { tiers, .. } => {
            crate::cards::resolve_threshold_tier(crate::cards::empty_field_count(player), tiers) > 0
        }
        CardEffect::OnPlayGainByAnimalTiers { animal, tiers, .. } => {
            crate::cards::animal_threshold_gain(player, *animal, tiers) > 0
        }
        // A135 家畜官: only the table row matching the owner's current
        // remaining rounds (including current round) exactly resolves.
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds, ..
        } => {
            let remaining = 15u8.saturating_sub(round);
            remaining == *remaining_rounds
        }
        // A136 監督官: on CardPlayed; the unstarted-rounds tier check
        // (14 - round vs the printed 3/6/9 table) happens in the handler,
        // so the scan always reports the effect triggerable.
        CardEffect::OnPlayGainByRemainingRounds { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        // A001/C002/E001: the fence/pasture-size restrictions live inside the
        // scope (A001: one-cell pasture only) and the handler simply finds no
        // legal site when the farm cannot take the stable, so the scan always
        // reports the effect triggerable.
        CardEffect::OnPlayBuildStable { .. } => true,
        CardEffect::OnPlayReturnStablesForGood { .. } => true,
        // A027 窯置き場: the granted build reads the improvement market and
        // the owner's supply inside the handler, so the scan reports it
        // triggerable only for the play event itself; a missing market entry
        // or an unpayable fixed cost resolves as a no-op there.
        CardEffect::OnPlayBuildMajorImprovement { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        // Only the committed worker-play path has an improvement decision
        // continuation; the direct play dispatcher must not buy here.
        CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows
        | CardEffect::OnPlayCarriageTrip => false,
        CardEffect::OnPlayRenovate { .. } => true,
        // On-play exchange triggers on card play (Before phase via dispatch_play).
        CardEffect::OnPlayExchange { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainAnimal { .. } => true,
        CardEffect::OnPlayPlowField { .. } => true,
        // A019/A044/A047/B020/D043: the placement writes the owner's
        // round-space schedule, which is always possible (target rounds past
        // 14 are dropped by the schedule helper), so the scan reports it
        // triggerable for the play that just resolved.
        CardEffect::OnPlayPlaceOnRoundSpaces { .. }
        | CardEffect::OnPlayPlaceAlternatingPayloads { .. }
        | CardEffect::OnPlayPlaceFoodOnChosenFutureRound => trigger.site == EventKind::CardPlayed,
        // B-deck on-play chapter 1: unconditional on CardPlayed; hand presence
        // and resource conditions are checked inside the handlers so the scan
        // always reports them triggerable.
        CardEffect::OnPlayBuildPasture { .. } => true,
        // E094 預言者: the granted fence action reads the farmyard and the
        // fence budget inside the handler, so the scan always reports the
        // effect triggerable; an unaffordable site resolves as a no-op.
        CardEffect::OnPlayBuildFences => true,
        // C135/E136: on CardPlayed; the tier check (unstarted rounds vs
        // thresholds) happens in the handler, so the scan always reports the
        // effect triggerable.
        CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. } => true,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => true,
        CardEffect::OnPlayGainByHandOccupationCount { .. } => true,
        CardEffect::OnPlayExchangeGain { .. } => true,
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => true,
        CardEffect::AfterWorkerGainAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { min_round, .. } => {
            trigger.site == EventKind::WorkerPlaced && can_offer_growth_for_penalty(ctx, *min_round)
        }
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => false,
        CardEffect::AfterWorkerSpendPlowField { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A164 柴刈り: the owner's own use of the listed wood accumulation
        // space; affordability is checked inside the handler.
        CardEffect::AfterWorkerSpendAnimalExchange { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerScheduleFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::HarvestBreedingOptionalBuy { .. } => false,
        CardEffect::AfterWorkerOptionalBuyBuildingResource { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|sp| spaces.contains(&sp))
        }
        CardEffect::AfterWorkerOptionalBuySpecificAnimal { space, animal, food_cost } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
                && !worker::fixed_animal_purchase_options(player, *animal, *food_cost, ctx.card_set).is_empty()
        }
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && matches!(
                    trigger.space,
                    Some(Space::SheepMarket | Space::PigMarket | Space::CattleMarket)
                )
        }
        CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|prev| player.rooms().saturating_sub(prev.rooms()) >= 1)
        }
        CardEffect::AfterWorkerGainPerAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerPayToScheduleFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalExchange { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // B147 緑衣の狩人: the owner's own use of one wood accumulation space
        // (the definition carries one effect per Forest / Copse / Grove row).
        CardEffect::AfterWorkerOptionalPayGoodGainAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A015 大工の手斧: after Forest/Copse/Grove with 7+ wood in supply
        CardEffect::AfterWorkerSpaceBuildStable {
            spaces, min_wood, ..
        } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && player.supply.wood >= *min_wood
        }
        // A149 House Artist: the card owner uses Traveling Players.
        CardEffect::AfterWorkerSpaceBuildRooms { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A018 車輪鋤: once per game, first person of round using Farmland/Cultivation
        // Note: first-person-of-round check is done in the handler (needs round state)
        CardEffect::AfterWorkerSpacePlowFields { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // A021 家族向け住宅: after Build Rooms while rooms > people
        CardEffect::AfterWorkerSpaceFamilyGrowth { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && player.rooms() > player.family as usize
        }
        // B128 配管工: after using the printed action space (Major
        // Improvement). The discounted renovation window's payable check runs
        // inside the handler, so the scan always reports the effect
        // triggerable (A023 shape).
        CardEffect::AfterWorkerSpaceGrantRenovation { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A023 採石事業所: after Western/Eastern Quarry
        CardEffect::AfterWorkerSpaceImprovementAction { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // A024 脱穀板: after Farmland/Cultivation
        CardEffect::AfterWorkerSpaceBakeBread { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // A095 釣り師: after the Fishing space. The pre-placement food count
        // lives in the dispatch snapshot, which this scan does not carry, so
        // the handler judges the threshold (the A052/A140 pattern).
        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A115 森林官: after a wood accumulation space (Forest/Copse/Grove).
        // Sow legality (empty plowed field + crop in supply) needs farm and
        // supply state, so the handler judges it; the scan only gates the
        // site and space (the A023/A024 pattern).
        CardEffect::AfterWorkerSpaceSowOneField { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // A066 餌皿: 市場使用後に同種の家畜を既に保有していれば grain 1
        CardEffect::AfterWorkerGainIfOwnsAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // A068 アスパラガスの贈り物: this is a fence-BUILD trigger, not a
        // Fencing-space trigger. Fencing and FarmRedevelopment both build
        // fences through worker actions, so the count reaches the handler via
        // the pre-action fence snapshot rather than an action-space gate.
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && a068_fence_count_reaches_round(trigger, player, round)
        }
        // A052 手投げ斧: the accumulation threshold needs the animal-market
        // ledger, which this scan does not carry; the handler judges the count
        // (A140/E111 pattern), so the scan only gates the site and space.
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => false,
        // Spec trigger `after_animal_acquisition` means acquisition
        // completion, not an event site — A153/B154 never join the generic
        // event scan (see `resolve_phase`'s scan; their fire routes call
        // `award_animal_acquisition_bonuses` directly). `false` keeps the
        // once-per-game guard from ever letting them wait for trigger order.
        CardEffect::Passive {
            rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
        } => special_food_points(ctx, card_id, trigger) > 0,
        CardEffect::Passive { .. } => true,
        CardEffect::Prerequisite { .. } | CardEffect::PlayCost { .. } => true,
        CardEffect::OpenAirFarmer => true,
        CardEffect::PlaceClayOnUnusedFarmyard => true,
        CardEffect::FreePlayRoundOneLaborStart => true,
        CardEffect::AfterWorkerBonusPoints { space, .. } => {
            trigger.event_kind == crate::registry::EventKind::WorkerPlaced
                && space.is_none_or(|s| trigger.space == Some(s))
        }
        // On-play effects always trigger when played — condition holds immediately.
        CardEffect::OnPlayChoiceGain { .. } => true,
        CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
        | CardEffect::OnPlayAddGoodToSingleRemainingFields
        | CardEffect::OnPlayPlowZigzagField
        | CardEffect::OnPlayReturnWorkerFromSpace { .. }
        | CardEffect::OnPlayDiscardGrainFieldForWood { .. }
        | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
        | CardEffect::OnPlayAddStoneToEmptyFields { .. } => true,
        CardEffect::OnPlayGainEachWithAtLeast { .. } => true,
        // A006 納屋: whether any pair matches needs the owner's built majors,
        // which this scan does not carry; the handler performs the owned-pair
        // check (E111/A140 pattern), so the scan holds trivially.
        CardEffect::OnPlayGainPerMatchingImprovement { .. }
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
        | CardEffect::OnPlayExchangeAnimal { .. }
        | CardEffect::OnPlayGainWoodPerAccumulationSpace
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlaySowCrop { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => true,
        // PostPlayPassLeft is pure zone-move metadata: hold trivially.
        CardEffect::PostPlayPassLeft => true,
        // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064).
        //
        // Optional round-start actions stay dormant in the generic scan for
        // the same reason as the A118 exchange (PR #385 review finding (c)):
        // `GameState::start_round` discards the dispatch Transition and only
        // re-checks `pending.is_some()` at the NEXT round boundary, so a
        // pause created here has no resolution window. Multiple owners would
        // also overwrite one shared `pending` slot mid-loop. The trigger
        // vocabulary, the dispatch wiring and the condition predicates are
        // all in place; only the player-decision channel (which field to
        // plow, which hand card to play, which animal to give) is missing,
        // and it needs a round-start plan channel before these can apply.
        CardEffect::StartRoundPlowFieldIfHouse { .. } => false,
        CardEffect::StartRoundCopyUnusedRoundSpace { .. } => false,
        CardEffect::StartRoundPlayOccupationIfLessonsUnderused { .. } => false,
        CardEffect::StartRoundPlayCardIfStoneHouse { .. } => false,
        // B106 is the exception that stays live: its gain is unconditional
        // once the round spaces hold goods (the handler does the goods
        // check), so it needs no player decision and can apply directly.
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => {
            trigger.site == EventKind::RoundStart
        }
        // A019/A044/A047/B020/D043: collection happens at every round start
        // for the card's own scheduled deliveries; whether anything stands
        // on this round's space is judged inside the handler (like B106's
        // goods check), so a card with nothing scheduled spends no budget.
        CardEffect::StartRoundCollectOwnRoundSpace => trigger.site == EventKind::RoundStart,
        CardEffect::StartRoundExchangeForFoodAndPoints { .. } => false,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => false,
        // Dormant: harvest-feeding effects are executed by the engine's
        // harvest step (harvest.rs); never triggerable via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingGainIfHouse { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. } => false,
        // Dormant: E083 牧人の笛 is executed directly by the engine's harvest
        // step; never triggerable via the phase scan.
        CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. } => false,
        // B054 肥料運搬車: fires only from the after-sow dispatch
        // (EventKind::AfterSow) right after the owner's Sow resolved; the
        // zero-stable case grants nothing (judged inside the handler, which
        // counts the standing stables).
        CardEffect::AfterSowGainPerStable { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_none_or(|sow| sow.is_unconditional)
        }
        // E079 土起こしシャベル: fires from the after-sow dispatch when at
        // least `min_fields` fields were sown (printed: 1). Unlike B054 it
        // does not require an unconditional sow; the payload-less legacy
        // dispatch keeps B054's fallback so direct probes still fire.
        CardEffect::AfterSowGainIfSownAtLeast { min_fields, .. } => {
            trigger.site == EventKind::AfterSow
                && player.last_sow_payload.as_ref().is_none_or(|sow| {
                    sow.sown_field_count >= *min_fields as usize
                })
        }
        // E071 牛糞: fires from the after-sow dispatch only when the rich
        // payload records at least one pasture-adjacent sown field; the
        // handler then pays per such field.
        CardEffect::AfterSowExtraCropOnPastureAdjacent { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_some_and(|sow| sow.sown_adjacent_to_pasture)
        }
        // A079 園芸用くわ: unconditional Sow (`sow_unconditional`) with a
        // vegetable planted in at least one field (`vegetables_planted`
        // min 1), judged on the rich payload the after-sow dispatcher
        // records. A payload-less legacy probe cannot prove a vegetable
        // was planted, so it stays silent; a restricted card-granted sow
        // payload has `is_unconditional == false` and never qualifies.
        CardEffect::AfterSowGainIfVegetableSown { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_some_and(|sow| sow.matches_unconditional_vegetables(1))
        }
        // C073 海藻肥料: every unconditional Sow; the round switch (grain
        // before round 11, vegetable from round 11) is resolved in the
        // handler. Payload-less legacy probes keep the B054 fallback
        // (no payload = the dispatcher's unconditional caller).
        CardEffect::AfterSowGainWithRoundAlternative { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_none_or(|sow| sow.is_unconditional && sow.sown_field_count > 0)
        }
        // B117 情報屋: end of each work phase, strictly more `good` than
        // `than` in supply. The strict inequality is judged here so the
        // handler stays an unconditional gain.
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { good, than, .. } => {
            trigger.site == EventKind::WorkPhaseEnd
                && player.supply.get(*good) > player.supply.get(*than)
        }
        CardEffect::SpecialBreed { .. }
        | CardEffect::NonHarvestRoundEndChooseExchange { .. }
        | CardEffect::NonHarvestRoundEndFoodDebt => {
            trigger.site == EventKind::RoundEnd && !crate::model::HARVEST_ROUNDS.contains(&round)
        }
        CardEffect::NonHarvestRoundEndBakeBread => {
            trigger.site == EventKind::RoundEnd
                && !crate::model::HARVEST_ROUNDS.contains(&round)
                && crate::engine::can_bake_bread(player)
        }
        // B139 森林科学者: every round's Return Home phase (harvest rounds
        // included) with no wood standing on the board's wood accumulation
        // spaces (Forest / Copse / Grove — the V03
        // `board_accumulation_total(Good(Wood)) == 0` reading; wood on
        // future round spaces and card-based wood spaces stay in the spec's
        // unresolved scope). The board ledger is threaded read-only from
        // `Game::dispatch_round_end`; a dispatch without it never fires
        // (the D054 マスの池 pattern).
        CardEffect::RoundEndGainIfBoardWoodEmpty { .. } => {
            trigger.site == EventKind::RoundEnd
                && ctx
                    .accumulations
                    .as_deref()
                    .is_some_and(|board| {
                        board
                            .iter()
                            .filter(|(&space, _)| {
                                matches!(
                                    crate::space_accum::space_accum_kind(space),
                                    Some(crate::space_accum::SpaceAccumKind::Good(
                                        crate::model::Good::Wood
                                    ))
                                )
                            })
                            .all(|(_, &qty)| qty == 0)
                    })
        }
        // B160 飲み屋の亭主: end of each work phase, every listed space
        // occupied (present in the round's used set).
        // Returning-home gains are resolved by their own pre-harvest queue.
        CardEffect::ReturningHomeGainIf { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. } => false,
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { spaces, .. } => {
            trigger.site == EventKind::WorkPhaseEnd
                && spaces.iter().all(|space| used_spaces.contains(space))
        }
        // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
        // C103/E102): only the site is gated here, because every one of them
        // needs the round number (B070 harvest round, B110 round 14), the
        // round card revealed this round (A096) or the accumulation ledger
        // (B116) - the E111/C111 handler-judged pattern.
        CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
        | CardEffect::StartRoundGainIfStoneStock { .. }
        | CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
        | CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
        | CardEffect::StartRoundBuildStableIfStoneHouse { .. }
        | CardEffect::StartRoundChooseExchange { .. }
        | CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
            trigger.site == EventKind::RoundStart
        }
        // A076 Cob: the work phase opens after the preparation phase and
        // before the first worker placement.
        CardEffect::WorkPhaseStartOptionalExchange { .. } => {
            trigger.site == EventKind::WorkPhaseStart
        }
        CardEffect::WorkPhaseStartGain { house, rooms, .. } => {
            trigger.site == EventKind::WorkPhaseStart
                && house.is_none_or(|h| player.house == h)
                && rooms.is_none_or(|r| player.rooms() == usize::from(r))
        }
        CardEffect::WorkPhaseStartGainPointsIfResources { required_goods, .. } => {
            trigger.site == EventKind::WorkPhaseStart
                && required_goods
                    .iter()
                    .all(|(good, min)| player.supply.get(*good) >= *min)
        }
        // Card counter effects — conditions
        CardEffect::OnPlayPlaceOnCard { .. } => true,
        CardEffect::AfterWorkerPlaceOnCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainFromCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterRenovationRestockCard { .. } => {
            trigger.site == EventKind::ClayConstruction
        }
        CardEffect::CardEmptyTrigger { .. } => trigger.site == EventKind::WorkerPlaced,
        CardEffect::CardThresholdTrigger { .. } => trigger.site == EventKind::WorkerPlaced,
        // A score rule never fires in the runtime effect scan. In particular,
        // E038's Fishing counter is the only effect that fires on that action.
        CardEffect::EndGameScoreFromCard { .. } => false,
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::StartRoundGainFromCard { condition, .. } => {
            trigger.site == EventKind::RoundStart
                && match condition {
                    crate::cards::RoundStartCardCondition::None => true,
                    crate::cards::RoundStartCardCondition::LastInTurnOrder => true,
                }
        }
        CardEffect::FeedingPhaseGainFromCard { .. } => trigger.site == EventKind::Harvest,
        CardEffect::AfterHarvestPlaceOnCard { .. } => trigger.site == EventKind::Harvest,
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => true,
        CardEffect::AfterWorkerPlowExtraFromCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::OnPlayPlaceFencesOnCard { .. } => true,
        CardEffect::BuildFenceFreeFromCard { .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(Space::Fencing)
        }
        CardEffect::StartRoundCardChoice { .. } => trigger.site == EventKind::RoundStart,
        CardEffect::AfterCardPlayGainFromCard { .. } => trigger.site == EventKind::CardPlayed,
        // The purchase boundary has more accurate acquisition data than
        // the worker scan (a Fireplace exchange does not change the count).
        CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. } => false,
        CardEffect::AfterMajorImprovementPlaceOnCard { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::AfterAnyWorkerPlaceOnCard { until_round, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && until_round.is_none_or(|last| u32::from(round) <= u32::from(last))
        }
        CardEffect::MajorImprovementFreeFromCard { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::AfterRoomBuildPlaceOnCard { .. }
        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(Space::FarmExpansion)
                && room_count_in_detail(trigger.sow_detail.as_ref()) > 0
        }
        // Major builds are handled at their acquisition boundary, not this scan.
        CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. } => false,
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger.improvement.is_some_and(is_fireplace_hearth_or_kiln)
        }
        CardEffect::AfterAnyImprovementPlaceOnCard { .. }
        | CardEffect::AfterImprovementGain { .. }
        | CardEffect::AfterImprovementChooseGain { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => trigger.site == EventKind::Harvest,
        CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
        | CardEffect::Anytime(_) => false,
        CardEffect::PlowField {
            trigger: plow_trigger,
            amount,
            cost,
            ..
        } => {
            if let Some((good, cost_amt)) = cost {
                if player.supply.get(*good) < *cost_amt {
                    return false;
                }
            }
            if super::worker::valid_plow_sites_for_player(player).len() < *amount as usize {
                return false;
            }
            match plow_trigger {
                crate::cards::PlowFieldTrigger::OnPlay => trigger.site == EventKind::CardPlayed,
                crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces } => {
                    trigger.site == EventKind::WorkerPlaced
                        && trigger.space.is_some_and(|s| spaces.contains(&s))
                }
                crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed {
                    spaces,
                    required_space,
                } => {
                    trigger.site == EventKind::WorkerPlaced
                        && trigger.space.is_some_and(|s| spaces.contains(&s))
                        && used_spaces.contains(required_space)
                }
                crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
                    trigger.site == EventKind::WorkerPlaced
                        && trigger.all_accumulated_animals_accommodated
                }
                // The post-play chain owns this choice after the minor's
                // immediate effects have fully resolved.
                crate::cards::PlowFieldTrigger::AfterMinorFromHand
                | crate::cards::PlowFieldTrigger::BeforeUnconditionalSow => false,
            }
        }
        CardEffect::AfterFenceBuildExchange { wood_amount, fence_amount, .. } => {
            can_offer_fence_build_exchange(trigger, player, card_id, *wood_amount, *fence_amount)
        }
        CardEffect::AfterFenceBuildStable { amount, wood_cost } => {
            if *amount == 0 || trigger.site != EventKind::WorkerPlaced {
                return false;
            }
            if !built_fences_in_action(trigger, player) {
                return false;
            }
            if trigger
                .previous_player
                .as_ref()
                .is_some_and(|prev| !prev.played_cards.iter().any(|id| id == card_id))
            {
                return false;
            }
            if player.supply.wood < *wood_cost {
                return false;
            }
            (0..crate::model::FARM_CELLS).any(|i| crate::engine::stable_site_available(player, i))
        }
        CardEffect::AfterFencePlaceSheepOnLargePasture { min_spaces, amount } => {
            trigger.site == EventKind::WorkerPlaced
                && *amount > 0
                && built_fences_in_action(trigger, player)
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    let prev_cells: std::collections::BTreeSet<usize> = prev
                        .pastures
                        .iter()
                        .flat_map(|p| p.cells.iter().copied())
                        .collect();
                    player.pastures.iter().any(|p| {
                        p.cells.len() >= *min_spaces as usize
                            && p.cells.iter().any(|c| !prev_cells.contains(c))
                    })
                })
        }
        CardEffect::AfterFenceNewPastureGain { amount, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && *amount > 0
                && built_fences_in_action(trigger, player)
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id) && {
                        let prev_cells: std::collections::BTreeSet<usize> = prev
                            .pastures
                            .iter()
                            .flat_map(|p| p.cells.iter().copied())
                            .collect();
                        player
                            .pastures
                            .iter()
                            .any(|p| p.cells.iter().any(|c| !prev_cells.contains(c)))
                    }
                })
        }
        CardEffect::AfterStableBuiltGainFood { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id)
                        && player.stables_committed() > prev.stables_committed()
                })
        }
        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id)
                        && player.occupied_stables() > prev.occupied_stables()
                })
        }
        CardEffect::AfterTurnMultipleStablesGainAnimal {
            min_stables,
            amount,
            ..
        } => {
            trigger.site == EventKind::WorkerPlaced
                && *amount > 0
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id)
                        && (player
                            .stables_committed()
                            .saturating_sub(prev.stables_committed())
                            as u32)
                            >= *min_stables
                })
        }
        CardEffect::AfterStableOrdinalGain {
            good_rewards,
            animal_rewards,
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    if !prev.played_cards.iter().any(|id| id == card_id) {
                        return false;
                    }
                    let prev_s = prev.stables_committed() as u32;
                    let post_s = player.stables_committed() as u32;
                    post_s > prev_s
                        && ((prev_s + 1)..=post_s).any(|ord| {
                            good_rewards.iter().any(|(o, _, _)| *o == ord)
                                || animal_rewards.iter().any(|(o, _, _)| *o == ord)
                        })
                })
        }
        // D070 is executed plan-driven by `Game::harvest` before `harvest_fields`.
        CardEffect::HarvestFieldOptionalAddCrop { .. }
        // The dedicated harvest window owns this decision. Ordinary field
        // dispatch also runs on previews and must not open a second window.
        | CardEffect::HarvestFieldBonusExchange { .. }
        | CardEffect::EndScoringGainVegetablesByCardSets => false,
        CardEffect::SkipNextHarvest | CardEffect::SowYieldDelta { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        CardEffect::ReplantLastCropAfterHarvest | CardEffect::StableFertilizerExtraHarvest => false,
        CardEffect::HarvestFinalBonusExchange { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::AfterWorkerOptionalMultiExchange { space, .. }
        | CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. } => false,
        CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => false,
        CardEffect::OtherPlayerReactionCard { .. } => false,
        CardEffect::OtherPlayerInterruptCard { .. } => false,
        CardEffect::HardCluster2Card { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainPerRemainingRound { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainByMajorImprovementsThresholds { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        CardEffect::AfterOccupationPlayOrderReward { .. } => false,
        CardEffect::OnPlayGainBySpace { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::HarvestStartBuyAnimalPerPasture { .. } => false,
        // E138: the species choice is queued by the engine's post-work
        // AfterCardPlay scan, never by the generic event scan.
        CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => false,
        CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => false,
        CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
            min_rooms,
            min_stables,
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    player.rooms().saturating_sub(prev.rooms()) >= *min_rooms
                        && player
                            .occupied_stables()
                            .saturating_sub(prev.occupied_stables())
                            >= *min_stables
                })
        }
        CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => false,
        // CardStackLoad (D126): created by the engine's play executor, so the
        // generic phase scan must never report it as triggerable.
        CardEffect::CardStackLoad { .. } => false,
        CardEffect::SpendResource { trigger: spec, .. } => match spec {
            crate::cards::SpendResourceTrigger::AfterWorkerSpaces { spaces, .. } => {
                trigger.site == EventKind::WorkerPlaced
                    && trigger.space.is_some_and(|s| spaces.contains(&s))
            }
            crate::cards::SpendResourceTrigger::AfterBakeBread => {
                trigger.site == EventKind::AfterBakeBread && trigger.baked
            }
            // Harvest triggers are executed plan-driven in src/harvest.rs.
            crate::cards::SpendResourceTrigger::HarvestStart
            | crate::cards::SpendResourceTrigger::HarvestFieldPhase
            | crate::cards::SpendResourceTrigger::HarvestFeeding => false,
        },
        CardEffect::HarvestStartBasketCarrierPurchase { .. } => false,
        // E140 荷馬車の運転手: only the owner's own placement counts, and only
        // on a building-resource accumulation space, during the round after
        // the round the card was played. The round window and the space set
        // are cheap to test here, so the scan stays quiet outside them (the
        // amount of building resources taken is judged by the handler).
        CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| {
                    crate::cards::building_resource_accumulation_spaces().contains(&s)
                })
                && crate::bonus_scoring_ops::card_play_round(player, card_id)
                    .is_some_and(|played_round| played_round.checked_add(1) == Some(round))
        }
        #[cfg(test)]
        CardEffect::PendingProbe { .. } => true,
    }
}
