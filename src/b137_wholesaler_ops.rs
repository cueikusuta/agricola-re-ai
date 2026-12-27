//! B137 卸売業者 (Wholesaler) card-stack operations.
//!
//! B137 stores an unordered multiset: one vegetable, one wild boar, one stone,
//! and one cattle. Only the four action-space cards revealed on round spaces
//! 8-11 trigger it. In the standard round deck those are Vegetable Seeds, Pig
//! Market, Eastern Quarry, and Cattle Market respectively. Western Quarry is
//! a stage-2 space (rounds 5-7), not B137's stone space.

use crate::card_stack::{
    get_or_create_stack, get_stack, get_stack_mut, remove_stack, CardStackMode, CardStackRegistry,
    CardStackToken,
};
use crate::cards::CardDefinition;
use crate::engine::{place_animals, AnimalPlan};
use crate::model::{Animal, Game, Good, Player, RoundCard, Space};
use crate::pending::{PendingDecision, PendingKind};

/// Card identifier for B137 (Wholesaler / 卸売業者).
pub const B137_CARD_ID: &str = "B137";

/// Tokens initially placed on B137 (one each of Vegetable, Boar, Stone, Cattle).
pub const B137_INITIAL_TOKENS: [CardStackToken; 4] = [
    CardStackToken::Good(Good::Vegetable),
    CardStackToken::Animal(Animal::Boar),
    CardStackToken::Good(Good::Stone),
    CardStackToken::Animal(Animal::Cattle),
];

/// Map a B137 action-space type to its token without consulting the round deck.
/// This is the direct-space helper used by the small legacy ops API. Engine
/// dispatch must additionally check `b137_token_for_revealed_space`.
pub fn b137_token_for_space(space: Space) -> Option<CardStackToken> {
    match space {
        Space::VegetableSeeds => Some(CardStackToken::Good(Good::Vegetable)),
        Space::PigMarket => Some(CardStackToken::Animal(Animal::Boar)),
        Space::EasternQuarry => Some(CardStackToken::Good(Good::Stone)),
        Space::CattleMarket => Some(CardStackToken::Animal(Animal::Cattle)),
        _ => None,
    }
}

/// Return the token triggered by `space` only when that space is revealed on
/// one of round spaces 8-11 (zero-based indices 7-10). Later uses of the same
/// revealed space remain eligible; a space revealed elsewhere does not trigger.
pub fn b137_token_for_revealed_space(
    space: Space,
    revealed: &[RoundCard],
) -> Option<CardStackToken> {
    let token = b137_token_for_space(space)?;
    let revealed_in_scope = revealed.iter().enumerate().any(|(index, card)| {
        (7..=10).contains(&index) && Space::from(*card) == space
    });
    revealed_in_scope.then_some(token)
}

fn remove_b137_token(
    card_stacks: &mut CardStackRegistry,
    player: usize,
    token: &CardStackToken,
) -> Result<(), String> {
    let empty = {
        let stack = get_stack_mut(card_stacks, player, B137_CARD_ID)
            .ok_or_else(|| "B137 stack disappeared unexpectedly".to_string())?;
        let removed = stack.remove(token, 1)?;
        if removed != 1 {
            return Err(format!("failed to remove {token:?} from B137 stack"));
        }
        stack.is_empty()
    };
    if empty {
        remove_stack(card_stacks, player, B137_CARD_ID);
    }
    Ok(())
}

/// Apply one B137 animal gain through the canonical animal-placement rule.
/// `amount` is deliberately fixed to one by B137. The caller's surrounding
/// transaction restores the paused state if an interactive plan is invalid.
pub fn resolve_b137_animal_placement(
    player: &mut Player,
    definitions: &[CardDefinition],
    animal: Animal,
    amount: u32,
    plan: &AnimalPlan,
) -> Result<(), String> {
    if amount != 1 {
        return Err("B137 grants exactly one animal".into());
    }
    if plan.animal != animal {
        return Err(format!(
            "AnimalPlan kind {:?} does not match B137 animal {:?}",
            plan.animal, animal
        ));
    }
    place_animals(player, plan, amount, definitions)?;
    crate::card_events::award_animal_acquisition_bonuses_with_definitions(definitions, player)
}

/// Dispatch B137's after-worker effect using the real revealed round cards.
/// Goods are gained immediately. For an animal, interactive callers receive a
/// `ChooseAnimalPlacement` decision; headless apply and previews use the same
/// deterministic plan on a projected player, so no choice is invented in the
/// real state. The animal token is reserved when the decision opens and is
/// restored by the surrounding rollback if resolution fails.
pub fn dispatch_b137_after_worker(
    definitions: &[CardDefinition],
    player: usize,
    space: Space,
    revealed: &[RoundCard],
    players: &mut [Player],
    card_stacks: &mut CardStackRegistry,
    event_budget: &mut u32,
    allow_pause: bool,
) -> Result<Option<PendingDecision>, String> {
    if player >= players.len() {
        return Err(format!("invalid player index {player}"));
    }
    if !players[player]
        .played_cards
        .iter()
        .any(|id| id == B137_CARD_ID)
        || !definitions.iter().any(|card| card.id == B137_CARD_ID)
    {
        return Ok(None);
    }
    let Some(token) = b137_token_for_revealed_space(space, revealed) else {
        return Ok(None);
    };
    if !get_stack(card_stacks, player, B137_CARD_ID)
        .is_some_and(|stack| stack.contains(&token))
    {
        return Ok(None);
    }
    if *event_budget == 0 {
        return Err("event chain budget exhausted".into());
    }

    match token.clone() {
        CardStackToken::Good(good) => {
            let current = players[player].supply.get(good);
            let next = current
                .checked_add(1)
                .ok_or_else(|| "resource counter overflow".to_string())?;
            *event_budget -= 1;
            remove_b137_token(card_stacks, player, &token)?;
            players[player].supply.set(good, next);
            Ok(None)
        }
        CardStackToken::Animal(animal) => {
            let auto_plan = crate::card_events::auto_animal_plan(&players[player], animal, 1);
            // Validate the deterministic plan before committing anything. A
            // plan returning overflow to the general supply is legal and is
            // therefore not treated as a failed accommodation.
            let mut projected = players[player].clone();
            resolve_b137_animal_placement(
                &mut projected,
                definitions,
                animal,
                1,
                &auto_plan,
            )?;
            *event_budget -= 1;
            if !allow_pause {
                remove_b137_token(card_stacks, player, &token)?;
                players[player] = projected;
                return Ok(None);
            }

            // Reserving the token at the pause boundary prevents a resume from
            // offering the same gain twice. Invalid resolutions restore the
            // complete snapshot, including this token.
            remove_b137_token(card_stacks, player, &token)?;
            let decision = PendingDecision::new(
                0,
                player,
                PendingKind::ChooseAnimalPlacement {
                    source_card: B137_CARD_ID.to_owned(),
                    animal,
                    amount: 1,
                },
                String::new(),
                serde_json::json!({
                    "card": B137_CARD_ID,
                    // This is a dedicated after-worker scan. The sentinel
                    // cursor makes resume skip the already-completed actor
                    // phases rather than running them a second time.
                    "card_index": players[player].played_cards.len(),
                    "effect_index": 0,
                    "phase": "Interrupt",
                    "b137": true,
                    "auto_plan": auto_plan,
                }),
            );
            Ok(Some(decision))
        }
        CardStackToken::Marker => Err("unexpected marker token on B137".into()),
    }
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

/// Direct-space compatibility helper for focused B137 ops tests.
///
/// Engine code should use [`dispatch_b137_after_worker`] so the round-space
/// reveal condition is checked too. This helper grants only the mapped token,
/// uses normal animal placement (including returning overflow), and leaves the
/// token intact if the supplied plan is invalid.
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
    if !get_stack(&game.public.card_stacks, player, B137_CARD_ID)
        .is_some_and(|stack| stack.contains(&token))
    {
        return Ok(None);
    }

    let mut projected = game.public.players[player].clone();
    match token.clone() {
        CardStackToken::Good(good) => {
            let current = projected.supply.get(good);
            let next = current
                .checked_add(1)
                .ok_or_else(|| "resource counter overflow".to_string())?;
            projected.supply.set(good, next);
        }
        CardStackToken::Animal(animal) => {
            let plan = animal_plan.cloned().unwrap_or_else(|| {
                crate::card_events::auto_animal_plan(&projected, animal, 1)
            });
            resolve_b137_animal_placement(
                &mut projected,
                &game.card_set.definitions,
                animal,
                1,
                &plan,
            )?;
        }
        CardStackToken::Marker => return Err("unexpected marker token on B137".into()),
    }

    remove_b137_token(&mut game.public.card_stacks, player, &token)?;
    game.public.players[player] = projected;
    Ok(Some(token))
}

/// Number of tokens currently remaining on `player`'s B137 card.
pub fn remaining_b137_tokens(game: &Game, player: usize) -> usize {
    get_stack(&game.public.card_stacks, player, B137_CARD_ID).map_or(0, |s| s.len())
}

/// Returns true if `token` is still present on `player`'s B137 card.
pub fn b137_has_token(game: &Game, player: usize, token: &CardStackToken) -> bool {
    get_stack(&game.public.card_stacks, player, B137_CARD_ID)
        .is_some_and(|stack| stack.contains(token))
}
