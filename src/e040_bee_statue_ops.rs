//! E040 蜂の彫像 (Bee Statue) card-stack application ops (Kanban `t_9af2c1b5`, mechanism `t_8ad80548`).
//!
//! BGA spec (`data/bga-card-specs/E040.json`):
//! - On play: stack `[Vegetable, Stone, Grain, Stone, Grain]` on this card (bottom to top;
//!   `Grain` is on top and taken first).
//! - After worker space `DayLaborer`: take the top good from this card into the owner's supply.

use crate::card_stack::{
    get_or_create_stack, get_stack, get_stack_mut, remove_stack, CardStackMode, CardStackToken,
};
use crate::model::{Game, Good, Space, Supply};

/// Card identifier for E040 (Bee Statue / 蜂の彫像).
pub const E040_CARD_ID: &str = "E040";

/// Goods stacked on E040 in bottom-to-top LIFO order.
/// Popping from the top yields: Grain -> Stone -> Grain -> Stone -> Vegetable.
pub const E040_STACK_BOTTOM_TO_TOP: [Good; 5] = [
    Good::Vegetable,
    Good::Stone,
    Good::Grain,
    Good::Stone,
    Good::Grain,
];

fn credit_good(supply: &mut Supply, good: Good, amount: u32) {
    match good {
        Good::Wood => supply.gain(Good::Wood, amount),
        Good::Clay => supply.gain(Good::Clay, amount),
        Good::Reed => supply.gain(Good::Reed, amount),
        Good::Stone => supply.gain(Good::Stone, amount),
        Good::Food => supply.food += amount,
        Good::Grain => supply.grain += amount,
        Good::Vegetable => supply.vegetable += amount,
    }
}

/// Initialize E040's LIFO stack on `game.public.card_stacks` when played by `player`.
/// Returns the number of tokens placed on the card (5).
pub fn on_play_e040(game: &mut Game, player: usize) -> Result<usize, String> {
    if player >= game.public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    remove_stack(&mut game.public.card_stacks, player, E040_CARD_ID);
    let stack = get_or_create_stack(
        &mut game.public.card_stacks,
        player,
        E040_CARD_ID,
        CardStackMode::Stack,
    );
    let tokens: Vec<CardStackToken> = E040_STACK_BOTTOM_TO_TOP
        .iter()
        .copied()
        .map(CardStackToken::Good)
        .collect();
    stack.push_batch(tokens)?;
    Ok(stack.len())
}

/// Trigger E040 after `player` uses worker `space`.
///
/// If `space == Space::DayLaborer` and the owner's E040 stack is non-empty, pops the top
/// good token, credits +1 of that good to `player`'s supply, and cleans up the registry
/// entry once the stack becomes empty.
pub fn on_after_worker_space_e040(
    game: &mut Game,
    player: usize,
    space: Space,
) -> Result<Option<Good>, String> {
    if player >= game.public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    if space != Space::DayLaborer {
        return Ok(None);
    }
    let (popped, now_empty) = {
        let Some(stack) = get_stack_mut(&mut game.public.card_stacks, player, E040_CARD_ID) else {
            return Ok(None);
        };
        if stack.is_empty() {
            return Ok(None);
        }
        let token = stack.pop()?;
        (token, stack.is_empty())
    };
    if now_empty {
        remove_stack(&mut game.public.card_stacks, player, E040_CARD_ID);
    }
    match popped {
        CardStackToken::Good(good) => {
            credit_good(&mut game.public.players[player].supply, good, 1);
            Ok(Some(good))
        }
        other => Err(format!(
            "unexpected non-good token on E040 stack: {other:?}"
        )),
    }
}

/// Number of goods currently remaining on `player`'s E040 stack.
pub fn remaining_e040_tokens(game: &Game, player: usize) -> usize {
    get_stack(&game.public.card_stacks, player, E040_CARD_ID).map_or(0, |s| s.len())
}

/// Peek at the next (top) good on `player`'s E040 stack without popping it.
pub fn peek_e040_top(game: &Game, player: usize) -> Option<Good> {
    let stack = get_stack(&game.public.card_stacks, player, E040_CARD_ID)?;
    match stack.peek().ok()? {
        CardStackToken::Good(g) => Some(*g),
        _ => None,
    }
}
