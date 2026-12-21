//! Pure domain primitives for optional interrupts, trades, and triggered reactions
//! to other players' actions (`t_bcf3ae94`).
//!
//! Covers:
//! - A128 Riparian Builder (岸辺の建築士): other player uses Reed Bank -> build room (-1 clay / -2 stone)
//! - A142 Cordmaker (紐編み): any player takes >= 2 reed from Reed Bank -> +1 grain or 2 food -> 1 veg
//! - A150 Stagehand (舞台の裏方): other-player gate for the 小劇場 (Traveling
//!   Players) interrupt; the printed option set lives in
//!   `other_player_interrupt_t3_ops::A150ActionChoice`
//! - C149 Resource Recycler (資材再生業者): other player renovates to stone while owner has clay house -> 2 food for 1 clay room
//! - C152 Puppeteer (人形使い): other player uses Traveling Players -> pay them 1 food to play free occupation

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

/// House/room material for room-build interrupts (A128, C149).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomBuildMaterial {
    Wood,
    Clay,
    Stone,
}

/// Shared validation and payment errors for other-player interrupt primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterruptError {
    SelfActionNotAllowed,
    ConditionNotMet,
    InsufficientResource {
        good: Good,
        required: u32,
        available: u32,
    },
}

fn pay_bundle_atomic(supply: &mut Supply, cost: &[(Good, u32)]) -> Result<(), InterruptError> {
    for &(good, required) in cost {
        let available = supply.get(good);
        if available < required {
            return Err(InterruptError::InsufficientResource {
                good,
                required,
                available,
            });
        }
    }
    for &(good, required) in cost {
        if required > 0 {
            let _ = supply.pay(good, required);
        }
    }
    Ok(())
}

/// Returns the discounted room-build resource cost for A128 Riparian Builder (岸辺の建築士):
/// - Wood: 5 wood + 2 reed (no discount)
/// - Clay: 4 clay + 2 reed (1 clay cheaper)
/// - Stone: 3 stone + 2 reed (2 stone cheaper)
pub fn riparian_builder_room_cost(material: RoomBuildMaterial) -> Vec<(Good, u32)> {
    match material {
        RoomBuildMaterial::Wood => vec![(Good::Wood, 5), (Good::Reed, 2)],
        RoomBuildMaterial::Clay => vec![(Good::Clay, 4), (Good::Reed, 2)],
        RoomBuildMaterial::Stone => vec![(Good::Stone, 3), (Good::Reed, 2)],
    }
}

/// Applies A128 Riparian Builder (岸辺の建築士) interrupt when another player uses Reed Bank.
/// Deducts the discounted room cost atomically from `owner_supply`.
pub fn apply_riparian_builder_interrupt(
    owner_supply: &mut Supply,
    actor_seat: usize,
    owner_seat: usize,
    material: RoomBuildMaterial,
) -> Result<(), InterruptError> {
    if actor_seat == owner_seat {
        return Err(InterruptError::SelfActionNotAllowed);
    }
    let cost = riparian_builder_room_cost(material);
    pay_bundle_atomic(owner_supply, &cost)
}

/// Optional choice for A142 Cordmaker (紐編み) when any player takes >= 2 reed from Reed Bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CordmakerChoice {
    GainGrain,
    BuyVegetable,
}

/// Applies A142 Cordmaker (紐編み) trigger when any player takes `reed_taken >= 2` from Reed Bank.
pub fn apply_cordmaker_interrupt(
    owner_supply: &mut Supply,
    reed_taken: u32,
    choice: CordmakerChoice,
) -> Result<(), InterruptError> {
    if reed_taken < 2 {
        return Err(InterruptError::ConditionNotMet);
    }
    match choice {
        CordmakerChoice::GainGrain => {
            owner_supply.set(Good::Grain, owner_supply.get(Good::Grain).saturating_add(1));
            Ok(())
        }
        CordmakerChoice::BuyVegetable => {
            pay_bundle_atomic(owner_supply, &[(Good::Food, 2)])?;
            owner_supply.set(
                Good::Vegetable,
                owner_supply.get(Good::Vegetable).saturating_add(1),
            );
            Ok(())
        }
    }
}

/// Legacy shared-primitive option set for A150 Stagehand (舞台の裏方).
///
/// The printed card text triggers on another player's use of the accumulation
/// space 小劇場 (Traveling Players) and offers the Fencing / Build Stables /
/// Build Rooms actions; that trigger gate and option set are implemented by
/// `other_player_interrupt_t3_ops::{a150_on_other_traveling_players,
/// A150ActionChoice}`. The `Cultivation` variant name is kept because the
/// protected `tests/other_player_interrupt_ops.rs` references it, and this
/// shared primitive intentionally carries no space parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StagehandAction {
    Cultivation,
    Fencing,
    BuildStables,
}

/// Validates the other-player gate of the A150 Stagehand (舞台の裏方) interrupt.
///
/// The trigger space (小劇場 / Traveling Players) is checked by
/// `a150_on_other_traveling_players`; this shared primitive only rejects the
/// card owner's own use, as pinned by `tests/other_player_interrupt_ops.rs`.
pub fn evaluate_stagehand_interrupt(
    actor_seat: usize,
    owner_seat: usize,
    choice: StagehandAction,
) -> Result<StagehandAction, InterruptError> {
    if actor_seat == owner_seat {
        return Err(InterruptError::SelfActionNotAllowed);
    }
    Ok(choice)
}

/// Applies C149 Resource Recycler (資材再生業者) interrupt when another player renovates
/// to Stone (including Wood -> Stone). Requires the owner to live in a Clay house; owner pays
/// 2 food to build 1 Clay room at no additional resource cost.
pub fn apply_resource_recycler_interrupt(
    owner_supply: &mut Supply,
    actor_seat: usize,
    owner_seat: usize,
    owner_house: RoomBuildMaterial,
) -> Result<(), InterruptError> {
    if actor_seat == owner_seat {
        return Err(InterruptError::SelfActionNotAllowed);
    }
    if owner_house != RoomBuildMaterial::Clay {
        return Err(InterruptError::ConditionNotMet);
    }
    pay_bundle_atomic(owner_supply, &[(Good::Food, 2)])
}

/// Outcome of C152 Puppeteer (人形使い) interrupt when another player uses Traveling Players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuppeteerOutcome {
    pub food_transferred_to_actor: u32,
    pub free_occupation_play_granted: bool,
}

/// Applies C152 Puppeteer (人形使い) interrupt: owner pays 1 food directly to `actor_supply`
/// to immediately play an occupation without paying an occupation cost.
pub fn apply_puppeteer_interrupt(
    owner_supply: &mut Supply,
    actor_supply: &mut Supply,
    actor_seat: usize,
    owner_seat: usize,
) -> Result<PuppeteerOutcome, InterruptError> {
    if actor_seat == owner_seat {
        return Err(InterruptError::SelfActionNotAllowed);
    }
    pay_bundle_atomic(owner_supply, &[(Good::Food, 1)])?;
    actor_supply.set(Good::Food, actor_supply.get(Good::Food).saturating_add(1));
    Ok(PuppeteerOutcome {
        food_transferred_to_actor: 1,
        free_occupation_play_granted: true,
    })
}
