//! D156 小売業者 (Retail Dealer) card-stack ops (Kanban `t_d3f1cbb7`).
//!
//! BGA spec (`data/bga-card-specs/D156.json`) & ledger (`data/bga-card-base-ledger.csv`):
//! - On play: place 3 Grain and 3 Food from the general supply onto D156
//!   (`CardStackMode::Multiset` in `game.public.card_stacks`).
//! - After worker space `Space::ResourceMarket`: mandatorily take 1 Grain and 1 Food
//!   from D156 into the owner's supply (up to 3 times until depleted).

use crate::card_stack::{
    get_or_create_stack, get_stack, get_stack_mut, remove_stack, CardStackMode, CardStackToken,
};
use crate::model::{Game, Good, Space};

/// Card identifier for D156 (Retail Dealer / 小売業者).
pub const D156_CARD_ID: &str = "D156";

/// Initial grain count placed on D156 on play.
pub const D156_INITIAL_GRAIN: u32 = 3;

/// Initial food count placed on D156 on play.
pub const D156_INITIAL_FOOD: u32 = 3;

/// Outcome of a D156 trigger after using `Space::ResourceMarket`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct D156Gain {
    pub grain: u32,
    pub food: u32,
}

/// Initialize D156's multiset on `game.public.card_stacks` with 3 Grain and 3 Food.
/// Returns the total token count placed on the card (6).
pub fn on_play_d156(game: &mut Game, player: usize) -> Result<usize, String> {
    if player >= game.public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    remove_stack(&mut game.public.card_stacks, player, D156_CARD_ID);
    let stack = get_or_create_stack(
        &mut game.public.card_stacks,
        player,
        D156_CARD_ID,
        CardStackMode::Multiset,
    );
    stack.add(CardStackToken::Good(Good::Grain), D156_INITIAL_GRAIN)?;
    stack.add(CardStackToken::Good(Good::Food), D156_INITIAL_FOOD)?;
    Ok(stack.len())
}

/// Trigger D156 after `player` uses worker `space`.
///
/// Only fires on `Space::ResourceMarket`. Takes up to 1 Grain and 1 Food from `player`'s
/// D156 card stack, credits them to `player.supply`, and cleans up the registry entry
/// once depleted. Returns `Ok(None)` on non-matching spaces or when already depleted.
pub fn on_after_worker_space_d156(
    game: &mut Game,
    player: usize,
    space: Space,
) -> Result<Option<D156Gain>, String> {
    if player >= game.public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    if space != Space::ResourceMarket {
        return Ok(None);
    }
    let (taken_grain, taken_food, now_empty) = {
        let Some(stack) = get_stack_mut(&mut game.public.card_stacks, player, D156_CARD_ID) else {
            return Ok(None);
        };
        let g = stack.remove(&CardStackToken::Good(Good::Grain), 1)?;
        let f = stack.remove(&CardStackToken::Good(Good::Food), 1)?;
        (g, f, stack.is_empty())
    };
    if now_empty {
        remove_stack(&mut game.public.card_stacks, player, D156_CARD_ID);
    }
    if taken_grain == 0 && taken_food == 0 {
        return Ok(None);
    }
    let supply = &mut game.public.players[player].supply;
    supply.grain += taken_grain;
    supply.food += taken_food;
    Ok(Some(D156Gain {
        grain: taken_grain,
        food: taken_food,
    }))
}

/// Remaining `(grain, food)` counts currently stored on `player`'s D156 card.
pub fn remaining_d156_goods(game: &Game, player: usize) -> (u32, u32) {
    let Some(stack) = get_stack(&game.public.card_stacks, player, D156_CARD_ID) else {
        return (0, 0);
    };
    (
        stack.count(&CardStackToken::Good(Good::Grain)),
        stack.count(&CardStackToken::Good(Good::Food)),
    )
}
