//! Action-triggered rebates, harvest sheep-tier food & scoring, room-build improvement
//! discounts, and bake-bread livestock bonuses (`D074`, `B039`, `D096`, `E057`).

use crate::model::{Good, Supply};

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let current = supply.get(good);
    supply.set(good, current.saturating_add(amount));
}

/// Applies `D074` Royal Wood (王家の木材) at the end of a turn in which the player used
/// Farm Expansion or built an Improvement.
///
/// Grants `wood_paid_on_qualifying_actions / 2` wood (rounded down) back to `supply`.
pub fn apply_d074_royal_wood_turn_end(
    qualifying_action_taken: bool,
    wood_paid_on_qualifying_actions: u32,
    supply: &mut Supply,
) -> u32 {
    if !qualifying_action_taken {
        return 0;
    }
    let rebate = wood_paid_on_qualifying_actions / 2;
    if rebate > 0 {
        add_good(supply, Good::Wood, rebate);
    }
    rebate
}

/// Applies `B039` Loom (機織り機) during each Field phase of Harvest.
///
/// Grants 1/2/3 food when the player owns at least 1/4/7 sheep respectively.
pub fn apply_b039_loom_field_phase(sheep_count: u32, supply: &mut Supply) -> u32 {
    let food = match sheep_count {
        0 => 0,
        1..=3 => 1,
        4..=6 => 2,
        _ => 3,
    };
    if food > 0 {
        add_good(supply, Good::Food, food);
    }
    food
}

/// Computes `B039` Loom (機織り機) end-game bonus points: 1 bonus point per 3 sheep.
pub fn score_b039_loom_bonus(sheep_count: u32) -> i32 {
    (sheep_count / 3) as i32
}

/// Applies `D096` Furniture Procurer (家具調達人) on play: immediately grants 2 wood.
pub fn apply_d096_furniture_procurer_on_play(supply: &mut Supply) -> u32 {
    add_good(supply, Good::Wood, 2);
    2
}

/// Follow-up improvement opportunity triggered by `D096` Furniture Procurer after building rooms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomBuildImprovementGrant {
    pub improvement_plays_offered: u32,
    pub wood_discount_per_improvement: u32,
}

/// Computes the follow-up improvement plays granted by `D096` Furniture Procurer whenever
/// `rooms_built` new rooms are constructed (1 improvement per room, each with 1 wood discount).
pub fn d096_improvement_grants_after_room_build(rooms_built: u32) -> RoomBuildImprovementGrant {
    RoomBuildImprovementGrant {
        improvement_plays_offered: rooms_built,
        wood_discount_per_improvement: if rooms_built > 0 { 1 } else { 0 },
    }
}

/// Applies `E057` Cheese Fondue (チーズフォンデュ) whenever the player bakes at least 1 grain
/// into bread.
///
/// Grants +1 food if the player owns at least 1 sheep, and +1 food if the player owns at least
/// 1 cattle (up to +2 food per bake action).
pub fn apply_e057_cheese_fondue_on_bake(
    grain_baked: u32,
    sheep_count: u32,
    cattle_count: u32,
    supply: &mut Supply,
) -> u32 {
    if grain_baked == 0 {
        return 0;
    }
    let mut bonus_food = 0;
    if sheep_count >= 1 {
        bonus_food += 1;
    }
    if cattle_count >= 1 {
        bonus_food += 1;
    }
    if bonus_food > 0 {
        add_good(supply, Good::Food, bonus_food);
    }
    bonus_food
}
