//! B137 卸売業者 (Wholesaler) card-stack application ops (Kanban `t_be0af48f`, mechanism `t_8ad80548`).
//!
//! BGA spec (`data/bga-card-specs/B137.json`):
//! - On play: place 1 Vegetable, 1 Wild Boar, 1 Stone, and 1 Cattle on this card
//!   (`CardStackMode::Multiset`).
//! - After worker space:
//!   - `Space::VegetableSeeds` -> take Vegetable (if still on card)
//!   - `Space::PigMarket` -> take Wild Boar (if still on card)
//!   - `Space::EasternQuarry` -> take Stone (if still on card)
//!     (the round-space cards of round spaces 8-11 are stage 3-4, and the
//!     Eastern Quarry is the stage-4 quarry)
//!   - `Space::CattleMarket` -> take Cattle (if still on card)

use crate::card_stack::{
    get_or_create_stack, get_stack, get_stack_mut, remove_stack, CardStackMode, CardStackToken,
};
use crate::engine::{place_animals, AnimalPlan};
use crate::model::{Animal, Game, Good, Player, Space, Tile};

/// Card identifier for B137 (Wholesaler / 卸売業者).
pub const B137_CARD_ID: &str = "B137";

/// Tokens initially placed on B137 (one each of Vegetable, Boar, Stone, Cattle).
pub const B137_INITIAL_TOKENS: [CardStackToken; 4] = [
    CardStackToken::Good(Good::Vegetable),
    CardStackToken::Animal(Animal::Boar),
    CardStackToken::Good(Good::Stone),
    CardStackToken::Animal(Animal::Cattle),
];

/// Map a round 8-11 action space to the corresponding B137 token, if any.
pub fn b137_token_for_space(space: Space) -> Option<CardStackToken> {
    match space {
        Space::VegetableSeeds => Some(CardStackToken::Good(Good::Vegetable)),
        Space::PigMarket => Some(CardStackToken::Animal(Animal::Boar)),
        Space::EasternQuarry => Some(CardStackToken::Good(Good::Stone)),
        Space::CattleMarket => Some(CardStackToken::Animal(Animal::Cattle)),
        _ => None,
    }
}

fn place_one_animal_default(player: &mut Player, animal: Animal) -> Result<(), String> {
    if player.pet.is_none() {
        player.pet = Some(animal);
        return Ok(());
    }
    for cell in &mut player.farm {
        if cell.stable && cell.stable_animal.is_none() && matches!(cell.tile, Tile::Empty) {
            cell.stable_animal = Some(animal);
            return Ok(());
        }
    }
    Err(format!(
        "cannot place {animal:?} from B137 without farm capacity or explicit AnimalPlan"
    ))
}

/// Initialize B137's multiset on `game.public.card_stacks` when played by `player`.
/// Returns the number of tokens placed on the card (4).
pub fn on_play_b137(game: &mut Game, player: usize) -> Result<usize, String> {
    if player >= game.public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    remove_stack(&mut game.public.card_stacks, player, B137_CARD_ID);
    let stack = get_or_create_stack(
        &mut game.public.card_stacks,
        player,
        B137_CARD_ID,
        CardStackMode::Multiset,
    );
    for token in B137_INITIAL_TOKENS {
        stack.add(token, 1)?;
    }
    Ok(stack.len())
}

/// Trigger B137 after `player` uses worker `space`.
///
/// If `space` matches one of B137's four round 8-11 spaces and that token is still on
/// `player`'s B137 multiset, grants the good or accommodates the animal (using `animal_plan`
/// when provided, otherwise pet/unoccupied-stable default placement), removes the token from
/// the card, and cleans up the registry entry once empty.
pub fn on_after_worker_space_b137(
    game: &mut Game,
    player: usize,
    space: Space,
    animal_plan: Option<&AnimalPlan>,
) -> Result<Option<CardStackToken>, String> {
    if player >= game.public.players.len() {
        return Err(format!("invalid player index {player}"));
    }
    let Some(token) = b137_token_for_space(space) else {
        return Ok(None);
    };
    let present = get_stack(&game.public.card_stacks, player, B137_CARD_ID)
        .is_some_and(|s| s.contains(&token));
    if !present {
        return Ok(None);
    }

    // Grant resource or accommodate animal first so failure leaves the card stack intact.
    match token {
        CardStackToken::Good(good) => {
            game.public.players[player].supply.gain(good, 1);
        }
        CardStackToken::Animal(animal) => {
            let p = &mut game.public.players[player];
            if let Some(plan) = animal_plan {
                if plan.animal != animal {
                    return Err(format!(
                        "AnimalPlan kind {:?} does not match B137 animal {:?}",
                        plan.animal, animal
                    ));
                }
                place_animals(p, plan, 1, &[])?;
            } else {
                place_one_animal_default(p, animal)?;
            }
        }
        CardStackToken::Marker => {
            return Err("unexpected marker token on B137".into());
        }
    }

    let now_empty = {
        let stack = get_stack_mut(&mut game.public.card_stacks, player, B137_CARD_ID)
            .ok_or_else(|| "B137 stack disappeared unexpectedly".to_string())?;
        let removed = stack.remove(&token, 1)?;
        if removed != 1 {
            return Err(format!("failed to remove {token:?} from B137 stack"));
        }
        stack.is_empty()
    };
    if now_empty {
        remove_stack(&mut game.public.card_stacks, player, B137_CARD_ID);
    }
    Ok(Some(token))
}

/// Number of tokens currently remaining on `player`'s B137 card.
pub fn remaining_b137_tokens(game: &Game, player: usize) -> usize {
    get_stack(&game.public.card_stacks, player, B137_CARD_ID).map_or(0, |s| s.len())
}

/// Returns true if `token` is still present on `player`'s B137 card.
pub fn b137_has_token(game: &Game, player: usize, token: &CardStackToken) -> bool {
    get_stack(&game.public.card_stacks, player, B137_CARD_ID).is_some_and(|s| s.contains(token))
}
