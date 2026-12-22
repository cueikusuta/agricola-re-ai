//! Post-feeding relief, stone-renovation triggers, and clay-to-stone conversion helpers for
//! `D076`, `D077`, `D162`, and `D163`.
//!
//! Covered cards:
//! - `D076` 生活保護 (Public Assistance): Immediately after a harvest's feeding phase, if you
//!   have 0 food, gain 1 wood and 1 clay.
//! - `D077` 再生レンガ (Recycled Clay): Whenever any player renovates to a stone house, gain
//!   1 clay for each newly renovated room.
//! - `D162` レンガ焼き (Brick Burner): Immediately gain 2 clay when played; at any time, you may
//!   exchange 2 clay for 1 stone or 3 clay for 2 stone.
//! - `D163` 旅する壁職人 (Traveling Mason): Immediately gain 2 stone when played; whenever
//!   another player renovates to a stone house or builds a stone room, gain 1 stone.
//!
//! Issue #2165 note: the two `apply_traveling_mason_*` helpers below are
//! standalone legacy operations kept for their existing callers/tests; the
//! engine does not call them. The authoritative in-engine path for the same
//! printed text is the common `CardEffect` vocabulary
//! (`AfterOtherPlayerRenovationToHouseGain` once per renovation,
//! `AfterOtherPlayerRoomBuildGain` once per room) resolved by
//! `card_events::dispatch_other_player_renovation`. The helper here grants
//! a flat 1 stone per event; engine callers must not use it for a
//! multi-room action (the vocabulary pays per room).

use crate::model::{Good, Supply};

/// Applies `D076` 生活保護 (Public Assistance) immediately after a harvest's feeding phase:
/// if `supply` has 0 food, grants 1 wood and 1 clay and returns `true`.
pub fn apply_public_assistance_post_feeding(supply: &mut Supply) -> bool {
    if supply.get(Good::Food) == 0 {
        supply.gain(Good::Wood, 1);
        supply.gain(Good::Clay, 1);
        true
    } else {
        false
    }
}

/// Applies `D077` 再生レンガ (Recycled Clay): whenever any player renovates to a stone house,
/// grants 1 clay per renovated room to `owner_supply`. Returns clay gained.
pub fn apply_recycled_clay_on_stone_renovation(
    owner_supply: &mut Supply,
    renovated_to_stone: bool,
    renovated_rooms: u32,
) -> u32 {
    if renovated_to_stone && renovated_rooms > 0 {
        owner_supply.gain(Good::Clay, renovated_rooms);
        renovated_rooms
    } else {
        0
    }
}

/// Applies the immediate play reward for `D162` レンガ焼き (Brick Burner): +2 clay.
pub fn apply_brick_burner_on_play(supply: &mut Supply) -> u32 {
    supply.gain(Good::Clay, 2);
    2
}

/// Anytime clay-to-stone exchange tier for `D162` レンガ焼き (Brick Burner).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrickBurnerTrade {
    /// 2 clay -> 1 stone.
    TwoClayForOneStone,
    /// 3 clay -> 2 stone.
    ThreeClayForTwoStone,
}

/// Applies an anytime exchange for `D162` レンガ焼き (Brick Burner). Returns stone gained.
pub fn apply_brick_burner_trade(
    supply: &mut Supply,
    trade: BrickBurnerTrade,
) -> Result<u32, String> {
    let (clay_cost, stone_gain) = match trade {
        BrickBurnerTrade::TwoClayForOneStone => (2, 1),
        BrickBurnerTrade::ThreeClayForTwoStone => (3, 2),
    };
    supply.pay(Good::Clay, clay_cost)?;
    supply.gain(Good::Stone, stone_gain);
    Ok(stone_gain)
}

/// Applies the immediate play reward for `D163` 旅する壁職人 (Traveling Mason): +2 stone.
pub fn apply_traveling_mason_on_play(supply: &mut Supply) -> u32 {
    supply.gain(Good::Stone, 2);
    2
}

/// Stone-house events observed by `D163` 旅する壁職人 (Traveling Mason).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoneHouseEvent {
    RenovateToStone,
    BuildStoneRoom,
    Other,
}

/// Legacy standalone operation for `D163` 旅する壁職人 (Traveling Mason):
/// grants 1 stone to `owner_supply` whenever another player renovates to a
/// stone house or builds a stone room. Returns stone gained (`0` or `1`).
///
/// Not connected to the engine (Issue #2165): the live event path is the
/// `CardEffect::AfterOtherPlayerRenovationToHouseGain` /
/// `CardEffect::AfterOtherPlayerRoomBuildGain` vocabulary in
/// `card_events::dispatch_other_player_renovation`, where a room-build
/// action pays once per room built. This helper pays a flat 1 per event
/// and is retained only for its existing standalone tests.
pub fn apply_traveling_mason_trigger(
    owner: usize,
    actor: usize,
    event: StoneHouseEvent,
    owner_supply: &mut Supply,
) -> u32 {
    if actor != owner
        && matches!(
            event,
            StoneHouseEvent::RenovateToStone | StoneHouseEvent::BuildStoneRoom
        )
    {
        owner_supply.gain(Good::Stone, 1);
        1
    } else {
        0
    }
}
