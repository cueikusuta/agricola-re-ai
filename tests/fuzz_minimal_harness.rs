//! Minimal fuzz harness: fixed-seed random legal playouts with invariant checks.
//!
//! This test plays a small number of complete games by sampling uniformly from
//! the engine's legal action spaces, and calls `Game::validate()` (the rule
//! invariants checker) after every action. It is intentionally minimal:
//! - Single player count (2 players)
//! - No additional action space
//! - No cards
//! - Fixed seeds for reproducibility
//! - Small N to complete within CI time budget.

use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::policy::{RandomPolicy, SimpleDetails, SpacePolicy};
use agricola_re_ai::{Config, Game};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Maximum actions per game before giving up (safety bound).
const MOVE_LIMIT: usize = 400;

/// Fixed seeds for reproducible fuzz runs. Keep N small for CI speed.
const FUZZ_SEEDS: [u64; 3] = [0xC0FFEE, 0xBADF00D, 0xDEADBEEF];

/// Play one complete game with the given seed, checking invariants every turn.
fn play_one_game(seed: u64) -> Result<(), String> {
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::new(config);
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xC0FFEE_C0FFEE_C0FF);

    for step in 0..MOVE_LIMIT {
        if game.public.finished {
            break;
        }
        let acting = game.public.active_player;
        let observation = game
            .observation(acting)
            .map_err(|e| format!("observation failed at step {step}: {e}"))?;
        let legal = game.legal_spaces();
        if legal.is_empty() {
            return Err(format!("no legal move at step {step}"));
        }
        let space = RandomPolicy
            .select(&observation, &legal, &mut rng)
            .ok_or_else(|| format!("space sampler returned nothing at step {step}"))?;
        let action = SimpleDetails
            .produce(&observation, space)
            .ok_or_else(|| format!("detail policy declined {space:?} at step {step}"))?;

        game.apply(action)
            .map_err(|e| format!("apply failed at step {step}: {e}"))?;

        // Core requirement: check rule invariants after every action.
        game.validate()
            .map_err(|e| format!("invariant violation after step {step}: {e}"))?;
    }

    if !game.public.finished {
        return Err(format!("game did not finish within {MOVE_LIMIT} actions"));
    }
    if game.public.round != 14 {
        return Err(format!(
            "finished in round {} instead of 14",
            game.public.round
        ));
    }
    Ok(())
}

#[test]
fn fuzz_minimal_fixed_seed_playouts_keep_invariants() {
    for seed in FUZZ_SEEDS {
        if let Err(e) = play_one_game(seed) {
            panic!("fuzz harness failed seed={seed}: {e}");
        }
    }
}

#[test]
fn fuzz_minimal_is_deterministic_for_fixed_seed() {
    // Same seed must produce identical trajectory.
    assert_eq!(play_one_game(12345), play_one_game(12345));
}
