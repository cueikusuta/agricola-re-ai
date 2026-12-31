//! Multiplayer trigger, passing-card, and milestone-pool card helpers for `A007`, `A131`, `A144`, and `A159`.
//!
//! Covered cards:
//! - `A007` 園芸用ナイフ (Gardening Knife): Immediately gain 1 food per grain field and 1 grain
//!   per vegetable field; pass this card into the left neighbor's hand instead of keeping it.
//! - `A131` 工芸指南 (Crafts Mentor): Whenever you build Joinery, Pottery, or Basketmaker's
//!   Workshop, you may play up to 2 occupations at no occupation cost.
//! - `A144` 係争物取り扱い人 (Dispute Handler): Place 3 reed and 4 clay on this card; the next
//!   player to reach 3 pastures / 5 field tiles takes the 3 reed / 4 clay (non-retroactive).
//! - `A159` 海の指物師 (Sea Joiner): Whenever another player uses "Fishing" or "Reed Bank", you
//!   may give them 1 wood to gain 2 or 3 food respectively from the general supply.
//!   These helpers are the shared semantics the live engine calls:
//!   `card_events::dispatch::dispatch_a159_joiner_offer` opens the owner's
//!   decision and `model::pending_resume` applies the accepted trade.

use crate::model::{Good, Space, Supply};

/// Result of resolving `A007` 園芸用ナイフ (Gardening Knife).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GardeningKnifeOutcome {
    pub food_gained: u32,
    pub grain_gained: u32,
    pub passed_to_player: usize,
}

/// Returns the clockwise left neighbor index for `player` in a `player_count`-player game.
///
/// The seat comes from the canonical
/// `post_play_destination::left_neighbor_seat`; this `usize`-returning
/// wrapper keeps its historical fallbacks for the neighbour-less cases
/// (an empty table yields seat 0, a solo/out-of-range seat yields the
/// seat itself) so existing callers observe no change.
pub fn left_neighbor(player: usize, player_count: usize) -> usize {
    crate::post_play_destination::left_neighbor_seat(player, player_count)
        .unwrap_or(if player_count == 0 { 0 } else { player })
}

/// Resolves `A007` 園芸用ナイフ (Gardening Knife): grants 1 food per grain field and 1 grain per
/// vegetable field, then returns the left neighbor who receives the card into their hand.
pub fn resolve_gardening_knife(
    supply: &mut Supply,
    player: usize,
    player_count: usize,
    grain_fields: u32,
    vegetable_fields: u32,
) -> GardeningKnifeOutcome {
    if grain_fields > 0 {
        supply.gain(Good::Food, grain_fields);
    }
    if vegetable_fields > 0 {
        supply.gain(Good::Grain, vegetable_fields);
    }
    GardeningKnifeOutcome {
        food_gained: grain_fields,
        grain_gained: vegetable_fields,
        passed_to_player: left_neighbor(player, player_count),
    }
}

/// Major improvement categories checked by `A131` 工芸指南 (Crafts Mentor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftMajorImprovement {
    /// 家具製作所 (Joinery).
    Joinery,
    /// 製陶所 (Pottery).
    Pottery,
    /// カゴ製作所 (Basketmaker's Workshop).
    BasketmakersWorkshop,
    /// Any other major improvement.
    Other,
}

/// Free occupation play grant from `A131` 工芸指南 (Crafts Mentor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CraftInstructorGrant {
    pub free_occupations_allowed: u32,
}

/// Evaluates how many cost-free occupations may be played via `A131` 工芸指南 (Crafts Mentor).
pub fn evaluate_craft_instructor(
    built_major: CraftMajorImprovement,
    occupations_in_hand: u32,
) -> CraftInstructorGrant {
    let cap = match built_major {
        CraftMajorImprovement::Joinery
        | CraftMajorImprovement::Pottery
        | CraftMajorImprovement::BasketmakersWorkshop => 2,
        CraftMajorImprovement::Other => 0,
    };
    CraftInstructorGrant {
        free_occupations_allowed: occupations_in_hand.min(cap),
    }
}

/// Shared resource pool held on `A144` 係争物取り扱い人 (Dispute Handler).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisputeHandlerPool {
    pub reed_remaining: u32,
    pub clay_remaining: u32,
}

impl Default for DisputeHandlerPool {
    fn default() -> Self {
        Self::new()
    }
}

/// Resources claimed from `A144` 係争物取り扱い人 (Dispute Handler) during a single state transition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DisputeHandlerClaim {
    pub reed_claimed: u32,
    pub clay_claimed: u32,
}

impl DisputeHandlerPool {
    /// Initializes the card pool with 3 reed and 4 clay.
    pub fn new() -> Self {
        Self {
            reed_remaining: 3,
            clay_remaining: 4,
        }
    }

    /// Checks non-retroactive milestone transitions (crossing `< 3 -> >= 3` pastures for 3 reed,
    /// and `< 5 -> >= 5` fields for 4 clay) and awards any newly claimed resources to `supply`.
    pub fn check_and_claim(
        &mut self,
        supply: &mut Supply,
        pastures_before: u32,
        pastures_after: u32,
        fields_before: u32,
        fields_after: u32,
    ) -> DisputeHandlerClaim {
        let mut claim = DisputeHandlerClaim::default();

        if self.reed_remaining > 0 && pastures_before < 3 && pastures_after >= 3 {
            claim.reed_claimed = self.reed_remaining;
            supply.gain(Good::Reed, claim.reed_claimed);
            self.reed_remaining = 0;
        }

        if self.clay_remaining > 0 && fields_before < 5 && fields_after >= 5 {
            claim.clay_claimed = self.clay_remaining;
            supply.gain(Good::Clay, claim.clay_claimed);
            self.clay_remaining = 0;
        }

        claim
    }
}

/// Accumulation spaces observed by `A159` 海の指物師 (Sea Joiner).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarineAccumSpace {
    /// 漁 (Fishing).
    Fishing,
    /// 葦原 (Reed Bank).
    ReedBank,
    /// Any other action space.
    Other,
}

impl MarineAccumSpace {
    /// Maps an action space to the `A159` accumulation category: 漁 (Fishing),
    /// 葦原 (Reed Bank), or anything else.
    pub fn from_space(space: Space) -> Self {
        match space {
            Space::Fishing => MarineAccumSpace::Fishing,
            Space::ReedBank => MarineAccumSpace::ReedBank,
            _ => MarineAccumSpace::Other,
        }
    }

    /// Food `A159` takes from the general supply for this space: 2 for 漁, 3 for
    /// 葦原, and `None` outside the printed scope.
    pub fn a159_food_reward(self) -> Option<u32> {
        match self {
            MarineAccumSpace::Fishing => Some(2),
            MarineAccumSpace::ReedBank => Some(3),
            MarineAccumSpace::Other => None,
        }
    }
}

/// Returns `true` if `A159` 海の指物師 (Sea Joiner) can trigger for `owner` when `actor` uses `space`.
pub fn marine_carpenter_can_trigger(
    owner: usize,
    actor: usize,
    space: MarineAccumSpace,
    owner_supply: &Supply,
) -> bool {
    actor != owner
        && matches!(
            space,
            MarineAccumSpace::Fishing | MarineAccumSpace::ReedBank
        )
        && owner_supply.get(Good::Wood) >= 1
}

/// Applies the optional `A159` 海の指物師 (Sea Joiner) trade: `owner` gives 1 wood to `actor` to
/// gain 2 food (Fishing) or 3 food (Reed Bank) from the general supply. Returns food gained.
pub fn apply_marine_carpenter_trade(
    owner: usize,
    actor: usize,
    space: MarineAccumSpace,
    owner_supply: &mut Supply,
    actor_supply: &mut Supply,
    accept_trade: bool,
) -> Result<u32, String> {
    if !accept_trade || actor == owner {
        return Ok(0);
    }
    let Some(food_reward) = space.a159_food_reward() else {
        return Ok(0);
    };
    owner_supply.pay(Good::Wood, 1)?;
    actor_supply.gain(Good::Wood, 1);
    owner_supply.gain(Good::Food, food_reward);
    Ok(food_reward)
}
