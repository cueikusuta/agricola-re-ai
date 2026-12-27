//! Minimal fuzz harness: fixed-seed random legal playouts with invariant checks.
//!
//! This test plays a small number of complete games by sampling uniformly from
//! the engine's legal action spaces, and checks the rule invariants after
//! every action via `rule_invariants::check_state_invariants` (which also runs
//! `Game::validate()`). It is intentionally minimal:
//! - Single player count (2 players)
//! - No additional action space
//! - No cards (`CardSet::default()`)
//! - Fixed seeds for reproducibility
//! - Small N to complete within CI time budget.

use agricola_re_ai::policy::{DetailPolicy, RandomPolicy, SimpleDetails, SpacePolicy};
use agricola_re_ai::rule_invariants::check_state_invariants;
use agricola_re_ai::{Config, Game};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Maximum actions per game before giving up (safety bound).
const MOVE_LIMIT: usize = 400;

/// Fixed seeds for reproducible fuzz runs. Keep N small for CI speed.
const FUZZ_SEEDS: [u64; 3] = [0xC0FFEE, 0xBADF00D, 0xDEADBEEF];

/// First rule-invariant violation, if any, as a human-readable description.
fn first_invariant_violation(game: &Game) -> Option<String> {
    let violations = check_state_invariants(game);
    violations.first().map(|violation| {
        format!(
            "{} ({}): {}",
            violation.code, violation.rule_ref, violation.message
        )
    })
}

/// Play one complete game with the given seed, checking invariants every turn.
fn play_one_game(seed: u64) -> Result<(), String> {
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::new(config);
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xC0FF_EEC0_FFEE_C0FF);

    if let Some(description) = first_invariant_violation(&game) {
        return Err(format!(
            "invariant violation on initial state: {description}"
        ));
    }

    for step in 0..MOVE_LIMIT {
        if game.public.finished {
            break;
        }
        let acting = game.public.active_player;
        let observation = game
            .observation(acting)
            .map_err(|e| format!("observation failed at step {step}: {e}"))?;
        let mut candidates = game.legal_spaces();
        if candidates.is_empty() {
            return Err(format!("no legal move at step {step}"));
        }
        // Some open spaces cannot be executed by the automatic detail policy
        // (e.g. GrainUtilization with nothing to bake or plant). When the
        // sampler hits one, drop that space and sample again, mirroring the
        // engine's own resolve_decision handling.
        let action = loop {
            let space = RandomPolicy
                .select(&observation, &candidates, &mut rng)
                .ok_or_else(|| format!("space sampler returned nothing at step {step}"))?;
            match SimpleDetails.produce(&observation, space) {
                Some(action) => break action,
                None => {
                    candidates.retain(|candidate| *candidate != space);
                    if candidates.is_empty() {
                        return Err(format!("no executable legal move at step {step}"));
                    }
                }
            }
        };

        game.apply(action)
            .map_err(|e| format!("apply failed at step {step}: {e}"))?;

        // Core requirement: check the rule invariants after every action.
        if let Some(description) = first_invariant_violation(&game) {
            return Err(format!(
                "invariant violation after step {step}: {description}"
            ));
        }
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
