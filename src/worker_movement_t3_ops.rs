//! Tier-3 worker movement, reuse, pre-return recall, and dual-space placement cards
//! (Kanban `t_4a260a0c`, 9 unimplemented cards):
//! - `A129` 放浪者 (Vagabond)
//! - `A130` ママっ子 (Mama's Boy)
//! - `B130` 汎農 (General Farmer)
//! - `B150` 大規模農家 (Large-Scale Farmer)
//! - `B152` 駆け出し画家 (Budding Painter)
//! - `C022` 籠椅子 (Wicker Chair)
//! - `C023` 雇用契約 (Employment Contract)
//! - `C150` オウムブリーダー (Parrot Breeder)
//! - `E010` 麦わら帽子 (Straw Hat)

use serde::{Deserialize, Serialize};

use crate::model::{Good, Player, Space};
use crate::worker_placement_ops::{
    SpaceOccupancyLedger, TurnOrderException, WorkPhaseTurnScheduler, WorkerTokenKind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerMovementCardKind {
    A129Vagabond,
    A130MamasBoy,
    B130GeneralFarmer,
    B150LargeScaleFarmer,
    B152BuddingPainter,
    C022WickerChair,
    C023EmploymentContract,
    C150ParrotBreeder,
    E010StrawHat,
}

/// Outcome of `E010` (Straw Hat) at the end of the work phase of rounds 3 and 6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum E010Choice {
    RelocateFarmlandWorker(Space),
    GainOneFood,
}

/// A129 放浪者 (Vagabond): after using `FarmExpansion` or `GrainSeeds`, returns the
/// paired space that the same person may immediately reuse (even if occupied).
pub fn a129_paired_space(used: Space) -> Option<Space> {
    match used {
        Space::FarmExpansion => Some(Space::GrainSeeds),
        Space::GrainSeeds => Some(Space::FarmExpansion),
        _ => None,
    }
}

/// A129 放浪者 (Vagabond): execute the same-person paired-space reuse (co-occupancy allowed).
pub fn a129_use_paired_space(
    ledger: &mut SpaceOccupancyLedger,
    owner: usize,
    used: Space,
) -> Result<Space, String> {
    let target = a129_paired_space(used)
        .ok_or_else(|| "A129 only triggers after FarmExpansion or GrainSeeds".to_string())?;
    ledger.place_worker(target, owner, WorkerTokenKind::RegularFamily, true)?;
    Ok(target)
}

/// A130 ママっ子 (Mama's Boy): once per round, a worker placed after the 2nd worker
/// (`placement_index >= 3`) may be placed on the 2nd worker's space to reuse it.
pub fn a130_place_on_second_worker_space(
    ledger: &mut SpaceOccupancyLedger,
    owner: usize,
    placement_index: u8,
    second_worker_space: Space,
    already_used_this_round: &mut bool,
) -> Result<(), String> {
    if *already_used_this_round {
        return Err("A130 can only be used once per round".to_string());
    }
    if placement_index < 3 {
        return Err("A130 requires placing a worker after the 2nd worker".to_string());
    }
    ledger.place_worker(
        second_worker_space,
        owner,
        WorkerTokenKind::RegularFamily,
        true,
    )?;
    *already_used_this_round = true;
    Ok(())
}

/// B130 汎農 (General Farmer): after using `GrainUtilization` or `Fencing`, pay 1 Food
/// to use the other space with the same person if it is unoccupied (max once per turn).
pub fn b130_paired_space(used: Space) -> Option<Space> {
    match used {
        Space::GrainUtilization => Some(Space::Fencing),
        Space::Fencing => Some(Space::GrainUtilization),
        _ => None,
    }
}

/// Pays 1 Food and then places a worker, rolling back the payment if placement
/// fails so a failed action never consumes food.
fn pay_food_with_rollback(
    player: &mut Player,
    ledger: &mut SpaceOccupancyLedger,
    target: Space,
    owner: usize,
    allow_co_occupancy: bool,
) -> Result<(), String> {
    if player.supply.get(Good::Food) < 1 {
        return Err("not enough Food to pay 1".to_string());
    }
    player.supply.pay(Good::Food, 1)?;
    if let Err(e) = ledger.place_worker(
        target,
        owner,
        WorkerTokenKind::RegularFamily,
        allow_co_occupancy,
    ) {
        player.supply.gain(Good::Food, 1);
        return Err(e);
    }
    Ok(())
}

/// B130 汎農: max once per turn (spec `max_per_turn: 1`). The caller tracks the
/// per-turn usage via `already_used_this_turn`; pass a fresh `false` each turn.
pub fn b130_use_paired_space(
    player: &mut Player,
    ledger: &mut SpaceOccupancyLedger,
    owner: usize,
    used: Space,
    already_used_this_turn: &mut bool,
) -> Result<Space, String> {
    if *already_used_this_turn {
        return Err("B130 can only be used once per turn".to_string());
    }
    let target = b130_paired_space(used)
        .ok_or_else(|| "B130 only triggers after GrainUtilization or Fencing".to_string())?;
    if ledger.is_occupied(target) {
        return Err("B130 target space must be unoccupied".to_string());
    }
    pay_food_with_rollback(player, ledger, target, owner, false)?;
    *already_used_this_turn = true;
    Ok(target)
}

/// B150 大規模農家 (Large-Scale Farmer): after using `FarmExpansion` or `MajorImprovement`,
/// if the other space is unoccupied, pay 1 Food to use that space with the same person.
pub fn b150_paired_space(used: Space) -> Option<Space> {
    match used {
        Space::FarmExpansion => Some(Space::MajorImprovement),
        Space::MajorImprovement => Some(Space::FarmExpansion),
        _ => None,
    }
}

/// B150 大規模農家: max once per turn (spec `max_per_turn: 1`, Compendium ERRATA:
/// once per turn, not once per round). The caller tracks the per-turn usage via
/// `already_used_this_turn`; pass a fresh `false` each turn.
pub fn b150_use_paired_space(
    player: &mut Player,
    ledger: &mut SpaceOccupancyLedger,
    owner: usize,
    used: Space,
    already_used_this_turn: &mut bool,
) -> Result<Space, String> {
    if *already_used_this_turn {
        return Err("B150 can only be used once per turn".to_string());
    }
    let target = b150_paired_space(used)
        .ok_or_else(|| "B150 only triggers after FarmExpansion or MajorImprovement".to_string())?;
    if ledger.is_occupied(target) {
        return Err("B150 target space must be unoccupied".to_string());
    }
    pay_food_with_rollback(player, ledger, target, owner, false)?;
    *already_used_this_turn = true;
    Ok(target)
}

/// Spaces treated as "Small Theater" (小劇場) or "Class" (授業) for B152, per the
/// spec notes: "pay food 1 to move the same worker to empty Small Theater or Class
/// space." `TravelingPlayers` is the Small Theater space; `Lessons`/`ExtraLessons`
/// are the Class (授業) spaces.
pub fn b152_is_valid_target(space: Space) -> bool {
    matches!(
        space,
        Space::TravelingPlayers | Space::Lessons | Space::ExtraLessons
    )
}

/// B152 駆け出し画家 (Budding Painter): after using `DayLaborer`, pay 1 Food to move
/// the same person to an unoccupied Small Theater (小劇場) or Class (授業) space.
pub fn b152_use_followup_after_day_laborer(
    player: &mut Player,
    ledger: &mut SpaceOccupancyLedger,
    owner: usize,
    target: Space,
) -> Result<(), String> {
    if !b152_is_valid_target(target) {
        return Err(
            "B152 target must be an unoccupied Small Theater (TravelingPlayers) or Class (Lessons/ExtraLessons) space"
                .to_string(),
        );
    }
    if ledger.is_occupied(target) {
        return Err("B152 target space must be unoccupied".to_string());
    }
    pay_food_with_rollback(player, ledger, target, owner, false)?;
    Ok(())
}

/// C022 籠椅子 (Wicker Chair): when played during the work phase, recall the owner's
/// first placed worker onto this card and schedule an immediate consecutive placement.
pub fn c022_recall_first_worker_and_schedule(
    first_placed_space: Option<Space>,
    recalled_on_card: &mut bool,
    scheduler: &mut WorkPhaseTurnScheduler,
    owner: usize,
) -> Result<Space, String> {
    let recalled_from = first_placed_space
        .ok_or_else(|| "C022 requires at least one worker placed earlier this phase".to_string())?;
    *recalled_on_card = true;
    scheduler.register_exception(owner, TurnOrderException::ConsecutiveInTurn);
    Ok(recalled_from)
}

/// C023 雇用契約 (Employment Contract): when both `DayLaborer` and `Lessons` are
/// unoccupied, one person may use both spaces in order, marking both as occupied.
pub fn c023_can_use_day_laborer_and_lessons(ledger: &SpaceOccupancyLedger) -> bool {
    !ledger.is_occupied(Space::DayLaborer) && !ledger.is_occupied(Space::Lessons)
}

pub fn c023_place_dual_space(
    ledger: &mut SpaceOccupancyLedger,
    owner: usize,
) -> Result<(), String> {
    if !c023_can_use_day_laborer_and_lessons(ledger) {
        return Err("C023 requires both DayLaborer and Lessons to be unoccupied".to_string());
    }
    ledger.place_worker(
        Space::DayLaborer,
        owner,
        WorkerTokenKind::RegularFamily,
        false,
    )?;
    ledger.place_worker(Space::Lessons, owner, WorkerTokenKind::RegularFamily, false)?;
    Ok(())
}

/// C150 オウムブリーダー (Parrot Breeder): on your turn, pay 1 Grain to use the action
/// space your right neighbor used on their immediately preceding turn (even if occupied;
/// cannot target an empty accumulation space).
pub fn c150_use_right_neighbor_space(
    player: &mut Player,
    ledger: &mut SpaceOccupancyLedger,
    owner: usize,
    right_neighbor_last_space: Option<Space>,
    is_empty_accumulation_space: bool,
) -> Result<Space, String> {
    let target = right_neighbor_last_space
        .ok_or_else(|| "C150 requires right neighbor to have just used a space".to_string())?;
    if is_empty_accumulation_space {
        return Err("C150 cannot target an empty accumulation space".to_string());
    }
    if player.supply.get(Good::Grain) < 1 {
        return Err("not enough Grain to pay 1".to_string());
    }
    player.supply.pay(Good::Grain, 1)?;
    if let Err(e) = ledger.place_worker(target, owner, WorkerTokenKind::RegularFamily, true) {
        player.supply.gain(Good::Grain, 1);
        return Err(e);
    }
    Ok(target)
}

/// E010 麦わら帽子 (Straw Hat): at the end of the work phases of rounds 3 and 6,
/// if the owner has a person on `Farmland`, either relocate that person to an unoccupied
/// action space or gain 1 Food.
pub fn e010_is_trigger_round(round: u8) -> bool {
    round == 3 || round == 6
}

pub fn e010_resolve_end_of_work_phase(
    player: &mut Player,
    ledger: &mut SpaceOccupancyLedger,
    owner: usize,
    round: u8,
    choice: E010Choice,
) -> Result<(), String> {
    if !e010_is_trigger_round(round) {
        return Err("E010 only triggers at the end of rounds 3 and 6".to_string());
    }
    let has_farmland_worker = ledger
        .occupants_of(Space::Farmland)
        .iter()
        .any(|tok| tok.player == owner);
    if !has_farmland_worker {
        return Err("E010 requires owner's worker on Farmland".to_string());
    }
    match choice {
        E010Choice::RelocateFarmlandWorker(target) => {
            if ledger.is_occupied(target) {
                return Err("E010 relocation target must be unoccupied".to_string());
            }
            // Move semantics: vacate the Farmland slot before placing the same
            // person on the target space, so the worker is never double-registered.
            let removed = ledger.remove_worker(Space::Farmland, owner)?;
            if let Err(e) = ledger.place_worker(target, owner, removed.kind.clone(), false) {
                // Roll back: put the worker back on Farmland.
                let _ = ledger.place_worker(Space::Farmland, owner, removed.kind, true);
                return Err(e);
            }
        }
        E010Choice::GainOneFood => {
            let food = player.supply.get(Good::Food);
            player.supply.set(Good::Food, food.saturating_add(1));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a129_vagabond_reuses_paired_space_even_when_occupied() {
        let mut ledger = SpaceOccupancyLedger::new();
        ledger
            .place_worker(Space::GrainSeeds, 1, WorkerTokenKind::RegularFamily, false)
            .expect("opponent on grain seeds");

        let target = a129_use_paired_space(&mut ledger, 0, Space::FarmExpansion)
            .expect("vagabond co-occupies grain seeds");
        assert_eq!(target, Space::GrainSeeds);
        assert_eq!(ledger.occupant_count(Space::GrainSeeds), 2);
    }

    #[test]
    fn a130_mamas_boy_reuses_second_worker_space_once_per_round() {
        let mut ledger = SpaceOccupancyLedger::new();
        ledger
            .place_worker(Space::ClayPit, 0, WorkerTokenKind::RegularFamily, false)
            .expect("2nd worker on clay pit");
        let mut used = false;

        assert!(
            a130_place_on_second_worker_space(&mut ledger, 0, 2, Space::ClayPit, &mut used)
                .is_err()
        );
        a130_place_on_second_worker_space(&mut ledger, 0, 3, Space::ClayPit, &mut used)
            .expect("3rd worker reuses 2nd worker's space");
        assert!(used);
        assert_eq!(ledger.occupant_count(Space::ClayPit), 2);
        assert!(
            a130_place_on_second_worker_space(&mut ledger, 0, 4, Space::ClayPit, &mut used)
                .is_err()
        );
    }

    #[test]
    fn b130_general_farmer_pays_food_for_unoccupied_paired_space() {
        let mut player = Player::new(0, 2);
        let mut ledger = SpaceOccupancyLedger::new();
        let mut used_this_turn = false;
        let target = b130_use_paired_space(
            &mut player,
            &mut ledger,
            0,
            Space::GrainUtilization,
            &mut used_this_turn,
        )
        .expect("use fencing after grain utilization");
        assert_eq!(target, Space::Fencing);
        assert_eq!(player.supply.get(Good::Food), 1);
        assert_eq!(ledger.occupant_count(Space::Fencing), 1);
        assert!(used_this_turn);
        assert!(
            b130_use_paired_space(
                &mut player,
                &mut ledger,
                0,
                Space::Fencing,
                &mut used_this_turn
            )
            .is_err(),
            "max once per turn must be enforced"
        );
    }

    #[test]
    fn b150_large_scale_farmer_pays_food_for_unoccupied_paired_space() {
        let mut player = Player::new(0, 2);
        let mut ledger = SpaceOccupancyLedger::new();
        let mut used_this_turn = false;
        let target = b150_use_paired_space(
            &mut player,
            &mut ledger,
            0,
            Space::FarmExpansion,
            &mut used_this_turn,
        )
        .expect("use major improvement after farm expansion");
        assert_eq!(target, Space::MajorImprovement);
        assert_eq!(player.supply.get(Good::Food), 1);
        assert!(used_this_turn);
        assert!(
            b150_use_paired_space(
                &mut player,
                &mut ledger,
                0,
                Space::MajorImprovement,
                &mut used_this_turn
            )
            .is_err(),
            "max once per turn must be enforced"
        );
    }

    #[test]
    fn b152_budding_painter_pays_food_after_day_laborer() {
        let mut player = Player::new(0, 2);
        let mut ledger = SpaceOccupancyLedger::new();
        // Forest is not a Small Theater / Class space: must be rejected.
        assert!(
            b152_use_followup_after_day_laborer(&mut player, &mut ledger, 0, Space::Forest)
                .is_err()
        );
        b152_use_followup_after_day_laborer(&mut player, &mut ledger, 0, Space::Lessons)
            .expect("move to unoccupied class space");
        assert_eq!(player.supply.get(Good::Food), 1);
        assert_eq!(ledger.occupant_count(Space::Lessons), 1);
        // Small Theater (TravelingPlayers) is also a valid target.
        let mut player2 = Player::new(0, 2);
        let mut ledger2 = SpaceOccupancyLedger::new();
        b152_use_followup_after_day_laborer(&mut player2, &mut ledger2, 0, Space::TravelingPlayers)
            .expect("move to unoccupied small theater");
    }

    #[test]
    fn c022_wicker_chair_recalls_first_worker_and_schedules_consecutive() {
        let mut recalled = false;
        let mut sched = WorkPhaseTurnScheduler::new(2, 0).expect("scheduler");
        let from = c022_recall_first_worker_and_schedule(
            Some(Space::Forest),
            &mut recalled,
            &mut sched,
            0,
        )
        .expect("recall first worker");
        assert_eq!(from, Space::Forest);
        assert!(recalled);
        assert_eq!(sched.consecutive_bonus_remaining.get(&0).copied(), Some(1));
    }

    #[test]
    fn c023_employment_contract_occupies_day_laborer_and_lessons() {
        let mut ledger = SpaceOccupancyLedger::new();
        assert!(c023_can_use_day_laborer_and_lessons(&ledger));
        c023_place_dual_space(&mut ledger, 0).expect("occupy both spaces");
        assert!(ledger.is_occupied(Space::DayLaborer));
        assert!(ledger.is_occupied(Space::Lessons));
        assert!(!c023_can_use_day_laborer_and_lessons(&ledger));
    }

    #[test]
    fn c150_parrot_breeder_pays_grain_to_copy_right_neighbor_space() {
        let mut player = Player::new(0, 2);
        player.supply.set(Good::Grain, 1);
        let mut ledger = SpaceOccupancyLedger::new();
        ledger
            .place_worker(Space::Lessons, 1, WorkerTokenKind::RegularFamily, false)
            .expect("right neighbor on lessons");

        assert!(c150_use_right_neighbor_space(
            &mut player,
            &mut ledger,
            0,
            Some(Space::Forest),
            true
        )
        .is_err());
        let target =
            c150_use_right_neighbor_space(&mut player, &mut ledger, 0, Some(Space::Lessons), false)
                .expect("copy right neighbor lessons");
        assert_eq!(target, Space::Lessons);
        assert_eq!(player.supply.get(Good::Grain), 0);
        assert_eq!(ledger.occupant_count(Space::Lessons), 2);
    }

    #[test]
    fn e010_straw_hat_relocates_or_gains_food_in_rounds_3_and_6() {
        let mut player = Player::new(0, 2);
        let mut ledger = SpaceOccupancyLedger::new();
        ledger
            .place_worker(Space::Farmland, 0, WorkerTokenKind::RegularFamily, false)
            .expect("owner on farmland");

        assert!(e010_resolve_end_of_work_phase(
            &mut player,
            &mut ledger,
            0,
            2,
            E010Choice::GainOneFood
        )
        .is_err());
        e010_resolve_end_of_work_phase(
            &mut player,
            &mut ledger,
            0,
            3,
            E010Choice::RelocateFarmlandWorker(Space::DayLaborer),
        )
        .expect("relocate in round 3");
        assert_eq!(ledger.occupant_count(Space::DayLaborer), 1);
        assert_eq!(
            ledger.occupant_count(Space::Farmland),
            0,
            "relocation must vacate Farmland"
        );

        // Round 6 is a separate trigger: place a worker back on Farmland first,
        // since the round-3 relocation vacated it (spec: worker_on_space farmland).
        ledger
            .place_worker(Space::Farmland, 0, WorkerTokenKind::RegularFamily, false)
            .expect("owner back on farmland for round 6");
        e010_resolve_end_of_work_phase(&mut player, &mut ledger, 0, 6, E010Choice::GainOneFood)
            .expect("gain 1 food in round 6");
        assert_eq!(player.supply.get(Good::Food), 3);
    }
}
