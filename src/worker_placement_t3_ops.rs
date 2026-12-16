//! Rule helpers for the tier-3 worker placement, occupancy-ignoring,
//! multi-placement, deferred-skip, and temporary-worker cards (Issue #592 /
//! Kanban `t_e1000f0d`, 11 cards):
//! - `A022` 電報 (Telegram)
//! - `A092` 養父母 (Adoptive Parents)
//! - `A094` 怠惰な種まき (Lazy Sowman)
//! - `B094` 家畜警護 (Stock Protector)
//! - `C042` 激しい空腹 (Ravenous Hunger)
//! - `C125` 夜間労働者 (Nightworker)
//! - `D024` 兄弟愛 (Brotherly Love)
//! - `D134` 牡蠣食べ (Oyster Eater)
//! - `D151` スピンドクター (Spin Doctor)
//! - `E093` 牽引役 (Motivator)
//! - `E125` 遅れてきた旅人 (Delayed Wayfarer)
//!
//! These are rule-resolution helpers only. None of the 11 cards is registered
//! as a playable `CardDefinition` yet: every one of them needs the worker
//! placement engine foundation (multi-occupant placement, in-turn consecutive
//! placement, deferred skip, preemptive/post-all turn-order exceptions, and
//! supply-derived temporary workers) to be wired into the work phase loop
//! first, which none of the existing `CardEffect` vocabulary can express.
//! Registering them with inert effects would make them playable no-ops, so
//! they stay unregistered and the specs keep `implementation_status:
//! "not_started"` until the foundation lands (card-worker.md §1/§4).

use serde::{Deserialize, Serialize};

use crate::model::{Good, Player, Space, Tile};
use crate::worker_placement_ops::{
    PlayerWorkerPool, SpaceOccupancyLedger, TemporaryWorkerReturnPolicy, TurnOrderException,
    WorkPhaseTurnScheduler, WorkerTokenKind,
};

pub const MAX_FAMILY_MEMBERS: u8 = 5;
pub const FINAL_ROUND: u8 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerPlacementCardKind {
    A022Telegram,
    A092AdoptiveParents,
    A094LazySowman,
    B094StockProtector,
    C042RavenousHunger,
    C125Nightworker,
    D024BrotherlyLove,
    D134OysterEater,
    D151SpinDoctor,
    E093Motivator,
    E125DelayedWayfarer,
}

/// Returns true if `space` is an accumulation action space.
pub fn is_accumulation_space(space: Space) -> bool {
    matches!(
        space,
        Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::SheepMarket
            | Space::WesternQuarry
            | Space::PigMarket
            | Space::CattleMarket
            | Space::EasternQuarry
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::TravelingPlayers
    )
}

/// Returns the building resource accumulated by `space`, if any.
pub fn building_resource_for_accumulation_space(space: Space) -> Option<Good> {
    match space {
        Space::Forest | Space::Copse | Space::Grove => Some(Good::Wood),
        Space::ClayPit | Space::Hollow => Some(Good::Clay),
        Space::ReedBank => Some(Good::Reed),
        Space::WesternQuarry | Space::EasternQuarry => Some(Good::Stone),
        _ => None,
    }
}

/// Returns true if `good` is one of the 4 building resources (Wood, Clay, Reed, Stone).
pub fn is_building_resource(good: Good) -> bool {
    matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
}

/// A022 電報 (Telegram): compute the marked future round (`current_round + fences_in_supply`),
/// or `None` if beyond round 14 or if `fences_in_supply == 0`. The printed
/// prerequisite 「ストックに柵が1本以上ある」 (at least 1 fence in the personal
/// supply) is enforced by the `fences_in_supply == 0` guard.
pub fn a022_marked_round(current_round: u8, fences_in_supply: u8) -> Option<u8> {
    if fences_in_supply == 0 {
        return None;
    }
    let target = current_round.saturating_add(fences_in_supply);
    if target <= FINAL_ROUND {
        Some(target)
    } else {
        None
    }
}

/// A022 電報 (Telegram): at the start of the marked round, grant 1 temporary worker
/// from personal supply (requires `permanent_family < 5`).
pub fn a022_grant_round_worker(
    current_round: u8,
    marked_round: Option<u8>,
    pool: &mut PlayerWorkerPool,
) -> bool {
    if marked_round == Some(current_round) && pool.permanent_family < MAX_FAMILY_MEMBERS {
        pool.grant_temporary_worker("A022", TemporaryWorkerReturnPolicy::ReturnToSupply);
        true
    } else {
        false
    }
}

/// A092 養父母 (Adoptive Parents): pay 1 Food so a newborn gained this round can act
/// immediately in the same round and clears newborn status (requires 2 Food at harvest).
pub fn a092_adopt_newborn(player: &mut Player, pool: &mut PlayerWorkerPool) -> Result<(), String> {
    if player.newborns == 0 {
        return Err("A092 requires at least one newborn gained this round".to_string());
    }
    player.supply.pay(Good::Food, 1)?;
    player.newborns -= 1;
    pool.remaining_permanent_this_round = pool.remaining_permanent_this_round.saturating_add(1);
    Ok(())
}

/// A094 怠惰な種まき (Lazy Sowman): the effect fires when the owner DECLINES the
/// unconstrained "Sow" action gained on their own turn (spec trigger
/// `sow_action_declined` with the `sow_unconditional` condition; the gained sow
/// may come from the board or a card per Appendix p.5). Taking the sow action
/// does NOT trigger the extra placement.
pub fn a094_declined_unconstrained_sow(sow_action_declined: bool, sow_unconditional: bool) -> bool {
    sow_action_declined && sow_unconditional
}

/// A094 怠惰な種まき (Lazy Sowman): placement legality for the follow-up worker —
/// any action space, even occupied, except an occupied `MeetingPlace`
/// (Compendium v4.1 errata / spec `except_space: meeting_place`).
pub fn a094_can_place_after_declined_sow(ledger: &SpaceOccupancyLedger, target: Space) -> bool {
    !(target == Space::MeetingPlace && ledger.is_occupied(Space::MeetingPlace))
}

/// A094 怠惰な種まき (Lazy Sowman): execute the immediate follow-up placement
/// after declining the unconstrained sow.
pub fn a094_place_followup_worker(
    ledger: &mut SpaceOccupancyLedger,
    pool: &mut PlayerWorkerPool,
    owner: usize,
    target: Space,
) -> Result<(), String> {
    if !a094_can_place_after_declined_sow(ledger, target) {
        return Err("A094 cannot place on an occupied MeetingPlace".to_string());
    }
    let token = pool.take_next_worker(false)?;
    ledger.place_worker(target, owner, token, true)
}

/// B094 家畜警護 (Stock Protector): each time the owner uses `Fencing` (Build Fences),
/// gain 2 Wood before the action and register 1 consecutive follow-up worker placement.
pub fn b094_on_fencing_use(
    player: &mut Player,
    scheduler: &mut WorkPhaseTurnScheduler,
    owner: usize,
) {
    let wood = player.supply.get(Good::Wood);
    player.supply.set(Good::Wood, wood.saturating_add(2));
    scheduler.register_exception(owner, TurnOrderException::ConsecutiveInTurn);
}

/// C042 激しい空腹 (Ravenous Hunger): immediately after using `VegetableSeeds`, may place
/// another unplaced person on an unoccupied accumulation space (spec step 1:
/// `grant_action` with `additional_worker`).
pub fn c042_can_place_after_vegetable_seeds(ledger: &SpaceOccupancyLedger, target: Space) -> bool {
    is_accumulation_space(target) && !ledger.is_occupied(target)
}

/// C042 激しい空腹 (Ravenous Hunger): the second spec step — gain 1 of the kind of
/// good that accumulates on the chosen accumulation space (spec step 2:
/// `gain_resource` with `resource: accumulation_good, amount: 1`). Animal
/// markets (Sheep/Pig/Cattle) accumulate animals tracked by the engine's
/// animal payload rather than a `Good`, so this returns `None` there; the
/// engine wiring must grant those through the animal pipeline.
pub fn c042_accumulated_good_gain(target: Space) -> Option<Good> {
    target.accumulation().map(|(good, _)| good)
}

/// C042 激しい空腹 (Ravenous Hunger): register the immediate consecutive placement after `VegetableSeeds`.
pub fn c042_trigger_after_vegetable_seeds(scheduler: &mut WorkPhaseTurnScheduler, owner: usize) {
    scheduler.register_exception(owner, TurnOrderException::ConsecutiveInTurn);
}

/// C125 夜間労働者 (Nightworker): before start player begins the round, owner may place
/// 1 normal person on an unoccupied accumulation space of a building resource of which
/// they currently hold 0 in personal supply.
pub fn c125_can_preempt_space(
    player: &Player,
    ledger: &SpaceOccupancyLedger,
    target: Space,
) -> bool {
    building_resource_for_accumulation_space(target)
        .is_some_and(|good| player.supply.get(good) == 0)
        && !ledger.is_occupied(target)
}

/// C125 夜間労働者 (Nightworker): schedule preemptive first placement for `owner`.
pub fn c125_schedule_preemptive_turn(scheduler: &mut WorkPhaseTurnScheduler, owner: usize) {
    scheduler.register_exception(owner, TurnOrderException::PreemptiveFirst);
}

/// D024 兄弟愛 (Brotherly Love): active ONLY while the owner has exactly 4 family members
/// (inactive at 2, 3, or 5).
pub fn d024_is_active(permanent_family: u8) -> bool {
    permanent_family == 4
}

/// D024 兄弟愛 (Brotherly Love): place the 3rd and 4th family members simultaneously;
/// the 4th worker may occupy the same space as the 3rd worker (or any unoccupied space).
pub fn d024_place_third_and_fourth(
    ledger: &mut SpaceOccupancyLedger,
    pool: &mut PlayerWorkerPool,
    owner: usize,
    space_third: Space,
    space_fourth: Space,
) -> Result<(), String> {
    if !d024_is_active(pool.permanent_family) {
        return Err("D024 is only active when permanent_family == 4".to_string());
    }
    if pool.remaining_permanent_this_round != 2 {
        return Err("D024 triggers only when placing the 3rd and 4th workers".to_string());
    }
    if ledger.is_occupied(space_third) {
        return Err("D024 third worker target space is already occupied".to_string());
    }
    let same_space = space_fourth == space_third;
    if !same_space && ledger.is_occupied(space_fourth) {
        return Err("D024 fourth worker cannot ignore another player's occupancy".to_string());
    }
    let third = pool.take_next_worker(false)?;
    let fourth = pool.take_next_worker(false)?;
    ledger.place_worker(space_third, owner, third, false)?;
    ledger.place_worker(space_fourth, owner, fourth, same_space)?;
    Ok(())
}

/// D134 牡蠣食べ (Oyster Eater): player-count gate. The `Fishing` accumulation
/// space does not exist in the 2-player game (verified ledger `eligible_2 =
/// no`), so the card can never fire there.
pub fn d134_is_active(player_count: usize) -> bool {
    player_count >= 3
}

/// D134 牡蠣食べ (Oyster Eater): whenever `Fishing` is used by any player, owner gains
/// 1 bonus VP and defers/skips their next person placement this round.
pub fn d134_on_fishing_used(
    bonus_vp: &mut i32,
    scheduler: &mut WorkPhaseTurnScheduler,
    owner: usize,
) {
    *bonus_vp += 1;
    scheduler.register_exception(owner, TurnOrderException::DeferredSkip);
}

/// D151 スピンドクター (Spin Doctor): player-count gate. The `TravelingPlayers`
/// (小劇場) accumulation space only exists in the 4-player game (verified
/// ledger `eligible_2 = no`, `eligible_3 = no`, `eligible_4 = yes`), so the
/// card is inert at 2-3 players.
pub fn d151_is_active(player_count: usize) -> bool {
    player_count == 4
}

/// D151 スピンドクター (Spin Doctor): the two rule decisions that
/// `data/bga-card-specs/D151.json` still lists under `review.unresolved_fields`.
/// The helpers do NOT bake in a default for either point — the engine wiring
/// must pass the decision explicitly once a primary source (BGA) resolves it:
/// - Occupied `MeetingPlace`: the Unofficial Compendium v4.1 errata forbids the
///   second worker there and keeps the start player marker in place, while BGA
///   forum reports claim the errata is not in effect on the platform.
/// - Self-recursion onto `TravelingPlayers` itself (chaining further follow-up
///   placements) is likewise undecided in the spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct D151FollowupOptions {
    /// Whether the follow-up person may go onto an already-occupied `MeetingPlace`.
    pub allow_occupied_meeting_place: bool,
    /// Whether the follow-up person may be placed back onto `TravelingPlayers`
    /// itself (recursive follow-up placements).
    pub allow_traveling_players_recursion: bool,
}

/// D151 スピンドクター (Spin Doctor): immediately after using `TravelingPlayers`, owner
/// may place another unplaced person on any action space (even occupied), subject to
/// the caller-resolved `options` for the two unresolved points above.
pub fn d151_can_place_after_traveling_players(
    ledger: &SpaceOccupancyLedger,
    target: Space,
    options: D151FollowupOptions,
) -> bool {
    if target == Space::TravelingPlayers {
        return options.allow_traveling_players_recursion;
    }
    if target == Space::MeetingPlace && ledger.is_occupied(Space::MeetingPlace) {
        return options.allow_occupied_meeting_place;
    }
    true
}

/// D151 スピンドクター (Spin Doctor): execute the follow-up placement after `TravelingPlayers`.
pub fn d151_place_followup_worker(
    ledger: &mut SpaceOccupancyLedger,
    pool: &mut PlayerWorkerPool,
    owner: usize,
    target: Space,
    options: D151FollowupOptions,
) -> Result<(), String> {
    if !d151_can_place_after_traveling_players(ledger, target, options) {
        return Err(format!(
            "D151 follow-up placement to {target:?} is disallowed by the placement options"
        ));
    }
    let token = pool.take_next_worker(false)?;
    ledger.place_worker(target, owner, token, true)
}

/// E093 牽引役 (Motivator): returns true if the player has 0 unused farm spaces.
pub fn e093_has_no_unused_farm_spaces(player: &Player) -> bool {
    player.farm.iter().enumerate().all(|(idx, cell)| {
        cell.tile != Tile::Empty
            || cell.stable
            || player.pastures.iter().any(|p| p.cells.contains(&idx))
    })
}

/// E093 牽引役 (Motivator): on the owner's first turn of a round, if they have 0 unused
/// farm spaces and a person token remains in personal supply (`permanent_family < 5`),
/// grant 1 temporary worker for this round.
pub fn e093_try_grant_first_turn_worker(player: &Player, pool: &mut PlayerWorkerPool) -> bool {
    if e093_has_no_unused_farm_spaces(player) && pool.permanent_family < MAX_FAMILY_MEMBERS {
        pool.grant_temporary_worker("E093", TemporaryWorkerReturnPolicy::ReturnToSupply);
        true
    } else {
        false
    }
}

/// E125 遅れてきた旅人 (Delayed Wayfarer): on play, immediately gain 1 building resource
/// of choice; only in the round this card is played, if a person token remains in personal
/// supply (`permanent_family < 5`), grant 1 temporary worker and schedule a
/// `PostAllPlacement` turn after all players finish placing their people.
pub fn e125_on_play(
    player: &mut Player,
    chosen_resource: Good,
    scheduler: &mut WorkPhaseTurnScheduler,
    pool: &mut PlayerWorkerPool,
    owner: usize,
) -> Result<bool, String> {
    if !is_building_resource(chosen_resource) {
        return Err(
            "E125 requires choosing a building resource (Wood/Clay/Reed/Stone)".to_string(),
        );
    }
    let current = player.supply.get(chosen_resource);
    player
        .supply
        .set(chosen_resource, current.saturating_add(1));
    if pool.permanent_family < MAX_FAMILY_MEMBERS {
        pool.grant_temporary_worker("E125", TemporaryWorkerReturnPolicy::ReturnToSupply);
        scheduler.register_exception(owner, TurnOrderException::PostAllPlacement);
        Ok(true)
    } else {
        Ok(false)
    }
}

/// E125 遅れてきた旅人 (Delayed Wayfarer): place the post-all-placement temporary worker
/// onto an unoccupied action space.
///
/// Consumes exactly the temporary worker granted by this card
/// (`source_card_id == "E125"`) — never a permanent family member and never a
/// temporary worker granted by a different card — so round-end return
/// accounting stays attributable. All fallible checks run BEFORE any state
/// mutation, so a rejected placement leaves pool and ledger untouched.
pub fn e125_place_post_all_worker(
    ledger: &mut SpaceOccupancyLedger,
    pool: &mut PlayerWorkerPool,
    owner: usize,
    target: Space,
) -> Result<(), String> {
    if ledger.is_occupied(target) {
        return Err("E125 post-all placement requires an unoccupied action space".to_string());
    }
    let index = pool
        .temporary_workers
        .iter()
        .rposition(|(source_card_id, _)| source_card_id == "E125")
        .ok_or_else(|| {
            "E125 post-all placement requires the temporary worker granted by E125".to_string()
        })?;
    let (source_card_id, return_policy) = pool.temporary_workers.remove(index);
    // `place_worker` can no longer fail here: `target` was verified unoccupied
    // above and nothing has mutated the ledger since that check.
    let token = WorkerTokenKind::Temporary {
        source_card_id,
        return_policy,
    };
    ledger.place_worker(target, owner, token, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a022_telegram_marks_round_and_grants_temp_worker() {
        assert_eq!(a022_marked_round(4, 5), Some(9));
        assert_eq!(a022_marked_round(10, 6), None);
        assert_eq!(a022_marked_round(4, 0), None);

        let mut pool = PlayerWorkerPool::new(3);
        assert!(!a022_grant_round_worker(8, Some(9), &mut pool));
        assert!(a022_grant_round_worker(9, Some(9), &mut pool));
        assert_eq!(pool.family_count_for_feeding_and_scoring(), 3);
        assert_eq!(pool.remaining_placeable_workers(), 4);
    }

    #[test]
    fn a092_adoptive_parents_pays_food_and_clears_newborn() {
        let mut player = Player::new(0, 2);
        player.newborns = 1;
        player.supply.set(Good::Food, 2);
        let mut pool = PlayerWorkerPool::new(3);
        pool.remaining_permanent_this_round = 2;

        a092_adopt_newborn(&mut player, &mut pool).expect("adopt newborn");
        assert_eq!(player.newborns, 0);
        assert_eq!(player.supply.get(Good::Food), 1);
        assert_eq!(pool.remaining_permanent_this_round, 3);
    }

    #[test]
    fn a094_lazy_sowman_triggers_on_declined_unconstrained_sow() {
        // Trigger: declining the unconstrained own-turn sow fires the effect;
        // taking the sow (or declining a constrained sow) does not.
        assert!(a094_declined_unconstrained_sow(true, true));
        assert!(!a094_declined_unconstrained_sow(false, true));
        assert!(!a094_declined_unconstrained_sow(true, false));

        let mut ledger = SpaceOccupancyLedger::new();
        ledger
            .place_worker(Space::Forest, 1, WorkerTokenKind::RegularFamily, false)
            .expect("opponent on forest");
        ledger
            .place_worker(
                Space::MeetingPlace,
                1,
                WorkerTokenKind::RegularFamily,
                false,
            )
            .expect("opponent on meeting place");

        assert!(a094_can_place_after_declined_sow(&ledger, Space::Forest));
        assert!(!a094_can_place_after_declined_sow(
            &ledger,
            Space::MeetingPlace
        ));

        let mut pool = PlayerWorkerPool::new(2);
        a094_place_followup_worker(&mut ledger, &mut pool, 0, Space::Forest)
            .expect("co-occupy forest");
        assert_eq!(ledger.occupant_count(Space::Forest), 2);
        assert!(
            a094_place_followup_worker(&mut ledger, &mut pool, 0, Space::MeetingPlace).is_err()
        );
    }

    #[test]
    fn b094_stock_protector_grants_two_wood_and_consecutive_turn() {
        let mut player = Player::new(0, 2);
        let wood_before = player.supply.get(Good::Wood);
        let mut sched = WorkPhaseTurnScheduler::new(2, 0).expect("scheduler");

        b094_on_fencing_use(&mut player, &mut sched, 0);
        assert_eq!(player.supply.get(Good::Wood), wood_before + 2);
        assert_eq!(sched.consecutive_bonus_remaining.get(&0).copied(), Some(1));
    }

    #[test]
    fn c042_ravenous_hunger_allows_unoccupied_accumulation_followup() {
        let mut ledger = SpaceOccupancyLedger::new();
        assert!(c042_can_place_after_vegetable_seeds(
            &ledger,
            Space::ClayPit
        ));
        assert!(!c042_can_place_after_vegetable_seeds(
            &ledger,
            Space::MeetingPlace
        ));
        ledger
            .place_worker(Space::ClayPit, 1, WorkerTokenKind::RegularFamily, false)
            .expect("occupy clay pit");
        assert!(!c042_can_place_after_vegetable_seeds(
            &ledger,
            Space::ClayPit
        ));

        // Second spec step: gain 1 of the kind of good accumulated on the
        // chosen accumulation space (animal markets accumulate animals, not
        // a `Good`).
        assert_eq!(c042_accumulated_good_gain(Space::ClayPit), Some(Good::Clay));
        assert_eq!(c042_accumulated_good_gain(Space::Grove), Some(Good::Wood));
        assert_eq!(c042_accumulated_good_gain(Space::Fishing), Some(Good::Food));
        assert_eq!(c042_accumulated_good_gain(Space::SheepMarket), None);

        let mut sched = WorkPhaseTurnScheduler::new(2, 0).expect("scheduler");
        c042_trigger_after_vegetable_seeds(&mut sched, 0);
        assert_eq!(sched.consecutive_bonus_remaining.get(&0).copied(), Some(1));
    }

    #[test]
    fn c125_nightworker_checks_zero_building_resource_and_preempts() {
        let mut player = Player::new(0, 2);
        player.supply.set(Good::Wood, 2);
        player.supply.set(Good::Stone, 0);
        let ledger = SpaceOccupancyLedger::new();

        assert!(!c125_can_preempt_space(&player, &ledger, Space::Forest));
        assert!(c125_can_preempt_space(
            &player,
            &ledger,
            Space::WesternQuarry
        ));
        assert!(!c125_can_preempt_space(&player, &ledger, Space::Fishing));

        let mut sched = WorkPhaseTurnScheduler::new(3, 0).expect("scheduler");
        c125_schedule_preemptive_turn(&mut sched, 2);
        assert_eq!(sched.preemptive_queue, vec![2]);
    }

    #[test]
    fn d024_brotherly_love_places_third_and_fourth_on_same_space_only_at_four() {
        assert!(d024_is_active(4));
        assert!(!d024_is_active(5));

        let mut ledger = SpaceOccupancyLedger::new();
        let mut pool = PlayerWorkerPool::new(4);
        pool.remaining_permanent_this_round = 2;

        d024_place_third_and_fourth(&mut ledger, &mut pool, 0, Space::Forest, Space::Forest)
            .expect("place 3rd and 4th on same space");
        assert_eq!(ledger.occupant_count(Space::Forest), 2);
        assert_eq!(pool.remaining_permanent_this_round, 0);
    }

    #[test]
    fn d134_oyster_eater_grants_vp_and_defers_next_turn() {
        // Player-count gate: Fishing does not exist in the 2-player game.
        assert!(!d134_is_active(2));
        assert!(d134_is_active(3));
        assert!(d134_is_active(4));

        let mut bonus_vp = 0;
        let mut sched = WorkPhaseTurnScheduler::new(3, 0).expect("scheduler");
        d134_on_fishing_used(&mut bonus_vp, &mut sched, 1);
        assert_eq!(bonus_vp, 1);
        assert_eq!(sched.deferred_skips.get(&1).copied(), Some(1));
    }

    #[test]
    fn d151_spin_doctor_allows_occupied_except_traveling_players_and_meeting_place() {
        // Player-count gate: TravelingPlayers (小劇場) only exists at 4 players.
        assert!(!d151_is_active(2));
        assert!(!d151_is_active(3));
        assert!(d151_is_active(4));

        let mut ledger = SpaceOccupancyLedger::new();
        ledger
            .place_worker(Space::ClayPit, 1, WorkerTokenKind::RegularFamily, false)
            .expect("occupy clay pit");
        ledger
            .place_worker(
                Space::MeetingPlace,
                1,
                WorkerTokenKind::RegularFamily,
                false,
            )
            .expect("occupy meeting place");

        // The two spec-unresolved decisions are caller-supplied options, not
        // baked-in assumptions. The Compendium v4.1 errata configuration
        // (occupied MeetingPlace forbidden, no TravelingPlayers recursion) is
        // exercised here as one documented configuration.
        let compendium = D151FollowupOptions {
            allow_occupied_meeting_place: false,
            allow_traveling_players_recursion: false,
        };
        assert!(d151_can_place_after_traveling_players(
            &ledger,
            Space::ClayPit,
            compendium
        ));
        assert!(!d151_can_place_after_traveling_players(
            &ledger,
            Space::TravelingPlayers,
            compendium
        ));
        assert!(!d151_can_place_after_traveling_players(
            &ledger,
            Space::MeetingPlace,
            compendium
        ));

        let mut pool = PlayerWorkerPool::new(2);
        pool.grant_temporary_worker("E093", TemporaryWorkerReturnPolicy::ReturnToSupply);
        d151_place_followup_worker(&mut ledger, &mut pool, 0, Space::ClayPit, compendium)
            .expect("followup on occupied clay pit");
        assert_eq!(ledger.occupant_count(Space::ClayPit), 2);
        // A denied follow-up placement must not consume the worker token.
        let placeable_before = pool.remaining_placeable_workers();
        assert!(d151_place_followup_worker(
            &mut ledger,
            &mut pool,
            0,
            Space::MeetingPlace,
            compendium
        )
        .is_err());
        assert_eq!(pool.remaining_placeable_workers(), placeable_before);

        // With the opposite (BGA-forum) configuration both placements become
        // legal — the helper itself no longer decides either point.
        let bga_forum = D151FollowupOptions {
            allow_occupied_meeting_place: true,
            allow_traveling_players_recursion: true,
        };
        assert!(d151_can_place_after_traveling_players(
            &ledger,
            Space::TravelingPlayers,
            bga_forum
        ));
        assert!(d151_can_place_after_traveling_players(
            &ledger,
            Space::MeetingPlace,
            bga_forum
        ));
    }

    #[test]
    fn e093_motivator_grants_temp_worker_only_when_farm_full() {
        let mut player = Player::new(0, 2);
        let mut pool = PlayerWorkerPool::new(4);
        assert!(!e093_try_grant_first_turn_worker(&player, &mut pool));

        for cell in &mut player.farm {
            if cell.tile == Tile::Empty {
                cell.tile = Tile::Room;
            }
        }
        assert!(e093_try_grant_first_turn_worker(&player, &mut pool));
        assert_eq!(pool.remaining_placeable_workers(), 5);
        assert_eq!(pool.family_count_for_feeding_and_scoring(), 4);
    }

    #[test]
    fn e125_delayed_wayfarer_grants_building_resource_and_post_all_temp_worker() {
        let mut player = Player::new(0, 2);
        let mut sched = WorkPhaseTurnScheduler::new(2, 0).expect("scheduler");
        let mut pool = PlayerWorkerPool::new(3);
        let mut ledger = SpaceOccupancyLedger::new();

        let granted =
            e125_on_play(&mut player, Good::Reed, &mut sched, &mut pool, 1).expect("play E125");
        assert!(granted);
        assert_eq!(player.supply.get(Good::Reed), 1);
        assert_eq!(sched.post_all_queue, vec![1]);

        e125_place_post_all_worker(&mut ledger, &mut pool, 1, Space::DayLaborer)
            .expect("place post-all temp worker");
        assert_eq!(ledger.occupant_count(Space::DayLaborer), 1);
        let summary = ledger.return_all_workers_home();
        assert_eq!(
            summary.temp_returned_to_supply,
            vec![(1, "E125".to_string())]
        );
    }

    #[test]
    fn e125_post_all_placement_rejects_without_mutating_and_picks_own_worker() {
        let mut ledger = SpaceOccupancyLedger::new();
        let mut pool = PlayerWorkerPool::new(2);

        // No E125-granted temporary worker: the placement is rejected and
        // neither the pool nor the ledger is mutated.
        let err = e125_place_post_all_worker(&mut ledger, &mut pool, 0, Space::DayLaborer)
            .expect_err("no E125 temp worker");
        assert!(err.contains("requires the temporary worker granted by E125"));
        assert_eq!(pool.remaining_permanent_this_round, 2);
        assert!(pool.temporary_workers.is_empty());
        assert!(!ledger.is_occupied(Space::DayLaborer));

        // A temporary worker from a DIFFERENT card must not be consumed.
        pool.grant_temporary_worker("E093", TemporaryWorkerReturnPolicy::ReturnToSupply);
        let err = e125_place_post_all_worker(&mut ledger, &mut pool, 0, Space::DayLaborer)
            .expect_err("only a foreign temp worker is in the pool");
        assert!(err.contains("requires the temporary worker granted by E125"));
        assert_eq!(pool.temporary_workers.len(), 1);
        assert_eq!(pool.temporary_workers[0].0, "E093");
        assert!(!ledger.is_occupied(Space::DayLaborer));

        // An occupied target is rejected before any pool mutation, so the
        // E125 worker stays in the pool for a legal placement afterwards.
        ledger
            .place_worker(Space::Forest, 1, WorkerTokenKind::RegularFamily, false)
            .expect("occupy forest");
        pool.grant_temporary_worker("E125", TemporaryWorkerReturnPolicy::ReturnToSupply);
        assert!(e125_place_post_all_worker(&mut ledger, &mut pool, 0, Space::Forest).is_err());
        assert_eq!(pool.temporary_workers.len(), 2);

        // With several temporary workers in the pool (A022 + E093 + E125),
        // exactly the E125-granted one is consumed.
        pool.grant_temporary_worker("A022", TemporaryWorkerReturnPolicy::ReturnToSupply);
        pool.grant_temporary_worker("E093", TemporaryWorkerReturnPolicy::ReturnToSupply);
        e125_place_post_all_worker(&mut ledger, &mut pool, 0, Space::DayLaborer)
            .expect("place the E125 temp worker");
        assert_eq!(ledger.occupant_count(Space::DayLaborer), 1);
        assert_eq!(
            ledger.occupants_of(Space::DayLaborer)[0].kind,
            WorkerTokenKind::Temporary {
                source_card_id: "E125".to_string(),
                return_policy: TemporaryWorkerReturnPolicy::ReturnToSupply,
            }
        );
        assert_eq!(pool.temporary_workers.len(), 3);
        assert!(pool
            .temporary_workers
            .iter()
            .all(|(source, _)| source != "E125"));
    }
}
