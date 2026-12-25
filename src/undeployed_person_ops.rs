//! Shared mechanism for immediate deployment of undeployed persons during the work phase.
//!
//! This module provides a common mechanism that allows a player to immediately deploy
//! an undeployed person (family member) on an action space during the work phase,
//! running the normal post-deployment processing (after-worker triggers, etc.).
//!
//! This is the foundation for cards like C003 馬車旅行 (Carriage Trip) but is
//! implemented as a standalone mechanism without any specific card dependency.

use crate::engine::{Action, Detail};
use crate::model::{Game, Space};

/// Result of deploying an undeployed person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeployUndeployedPersonResult {
    /// Deployment succeeded. Contains the action space used.
    Deployed { space: Space },
    /// No undeployed persons available (all family members already placed).
    NoUndeployedPersons,
    /// The specified action space is not available for the player.
    SpaceNotAvailable,
    /// The action detail is not valid for the specified space.
    InvalidDetail(String),
}

/// Checks if `player` has any undeployed persons remaining in the current round.
/// An undeployed person is a family member who has not yet been placed this round.
pub fn has_undeployed_person(game: &Game, player: usize) -> bool {
    if player >= game.public.workers_placed.len() || player >= game.public.work_quota.len() {
        return false;
    }
    game.public.workers_placed[player] < game.public.work_quota[player]
}

/// Deploys an undeployed person for `player` on `space` with `detail` during the work phase.
///
/// This function performs the complete worker placement flow:
/// 1. Validates that the player has an undeployed person
/// 2. Validates that the space is available for the player
/// 3. Executes the action (including cost payment, resource gains, etc.)
/// 4. Commits the worker placement (updates occupancy, used spaces, worker count)
/// 5. Runs post-work card effects (after-worker triggers, family growth settlement, field gains)
///
/// Returns `DeployUndeployedPersonResult::Deployed` on success, or an error variant on failure.
pub fn deploy_undeployed_person(
    game: &mut Game,
    player: usize,
    space: Space,
    detail: Detail,
) -> Result<DeployUndeployedPersonResult, String> {
    // Check if player has undeployed persons
    if !has_undeployed_person(game, player) {
        return Ok(DeployUndeployedPersonResult::NoUndeployedPersons);
    }

    // Check if space is available for the player
    // Note: We use available_spaces_for_resume to bypass the pending check,
    // since this is called during effect resolution where pending may be set.
    let available = game.available_spaces_for_resume();
    if !available.contains(&space) {
        return Ok(DeployUndeployedPersonResult::SpaceNotAvailable);
    }

    // Create the action
    let action = Action { space, detail };

    // Execute the work (this includes cost payment, resource gains, etc.)
    // We use execute_worker_with_field_gains which does the full flow:
    // execute_work -> settle_family_gains -> settle_field_gains
    let before_player = game.public.players[player].clone();
    let before_accumulations = game.public.accumulations.clone();
    let before_animal_accumulations = game.public.animal_accumulations.clone();
    game.execute_worker_with_field_gains(&before_player, &action)?;

    // Commit worker placement (updates occupancy, used spaces, worker count)
    game.commit_worker_placement(player, space);
    // Record the placement in the returning-home ledger (placement origin,
    // newborns, positive supply gains, played-card rounds), mirroring the
    // normal commit path so `WorkerReturning` consumers see these too.
    game.record_work_phase_commit(player, space, &before_player);

    // Run post-work card effects (after-worker triggers, etc.)
    // We use a mode that doesn't allow pausing since this is an immediate deployment
    // from a card effect, not a normal player action.
    use crate::engine::PostWorkMode;
    let _ = game.apply_post_work_card_effects(
        player,
        &action,
        &before_player,
        PostWorkMode::Commit {
            offer_order: false,
            defer_a142: false,
        },
        &before_accumulations,
        &before_animal_accumulations,
    )?;

    Ok(DeployUndeployedPersonResult::Deployed { space })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Detail;
    use crate::model::{Config, Space};

    /// Creates a basic 2-player game in round 1, work phase, with player 0 having 2 family members.
    fn setup_game() -> Game {
        let mut game = Game::new(Config {
            seed: 1,
            additional_action_space_enabled: false,
            players: 2,
        });
        // Set to round 1, work phase
        game.public.round = 1;
        // Player 0 has 2 family members (2 workers to place)
        game.public.players[0].family = 2;
        game.public.work_quota[0] = 2;
        game.public.workers_placed[0] = 0;
        // Player 1 has 2 family members
        game.public.players[1].family = 2;
        game.public.work_quota[1] = 2;
        game.public.workers_placed[1] = 0;
        game
    }

    #[test]
    fn test_has_undeployed_person() {
        let game = setup_game();
        // Player 0 has 2 family, 0 placed -> 2 undeployed
        assert!(has_undeployed_person(&game, 0));
        // Player 1 has 2 family, 0 placed -> 2 undeployed
        assert!(has_undeployed_person(&game, 1));

        // After placing one worker
        let mut game = setup_game();
        game.public.workers_placed[0] = 1;
        assert!(has_undeployed_person(&game, 0));

        // After placing all workers
        let mut game = setup_game();
        game.public.workers_placed[0] = 2;
        assert!(!has_undeployed_person(&game, 0));
    }

    #[test]
    fn test_deploy_undeployed_person_basic() {
        let mut game = setup_game();

        // Deploy a person to Forest (simple accumulation space)
        let result = deploy_undeployed_person(&mut game, 0, Space::Forest, Detail::None);
        assert!(matches!(
            result,
            Ok(DeployUndeployedPersonResult::Deployed {
                space: Space::Forest
            })
        ));

        // Verify worker was placed
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::Forest));
        assert_eq!(game.public.space_occupants.get(&Space::Forest), Some(&1));

        // Verify resources gained (Forest gives 3 wood)
        assert_eq!(game.public.players[0].supply.wood, 3);

        // Verify after-worker triggers ran (no specific triggers for Forest, but the framework ran)
    }

    #[test]
    fn test_deploy_undeployed_person_no_undeployed() {
        let mut game = setup_game();
        game.public.workers_placed[0] = 2; // All workers placed

        let result = deploy_undeployed_person(&mut game, 0, Space::Forest, Detail::None);
        assert!(matches!(
            result,
            Ok(DeployUndeployedPersonResult::NoUndeployedPersons)
        ));
    }

    #[test]
    fn test_deploy_undeployed_person_space_not_available() {
        let mut game = setup_game();
        // Pre-occupy Forest with player 1's worker
        game.public.used.insert(Space::Forest);
        game.public.space_occupants.insert(Space::Forest, 1);
        game.public.workers_placed[1] = 1;

        let result = deploy_undeployed_person(&mut game, 0, Space::Forest, Detail::None);
        assert!(matches!(
            result,
            Ok(DeployUndeployedPersonResult::SpaceNotAvailable)
        ));
    }

    #[test]
    fn test_deploy_undeployed_person_with_detail() {
        let mut game = setup_game();
        // Give player 0 resources to pay for Building a Room
        game.public.players[0].supply.wood = 5;
        game.public.players[0].supply.reed = 2;

        // Deploy a person to FarmExpansion with Build detail (build 1 room)
        let detail = Detail::Build {
            rooms: vec![1], // Build room at cell 1 (adjacent to starting room at cell 0)
            stables: vec![],
        };
        let result = deploy_undeployed_person(&mut game, 0, Space::FarmExpansion, detail);
        assert!(matches!(
            result,
            Ok(DeployUndeployedPersonResult::Deployed {
                space: Space::FarmExpansion
            })
        ));

        // Verify worker was placed
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::FarmExpansion));

        // Verify room was built
        assert!(matches!(
            game.public.players[0].farm[1].tile,
            crate::model::Tile::Room
        ));

        // Verify resources paid (5 wood + 2 reed for 1 room)
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.reed, 0);
    }

    #[test]
    fn test_deploy_undeployed_person_runs_after_worker_triggers() {
        let mut game = setup_game();
        // Give player 0 a Fireplace to enable Bake Bread
        game.public.players[0]
            .improvements
            .push(crate::model::Improvement::Fireplace2);
        game.public.players[0].supply.grain = 2;

        // Deploy a person to Forest
        let result = deploy_undeployed_person(&mut game, 0, Space::Forest, Detail::None);
        assert!(matches!(
            result,
            Ok(DeployUndeployedPersonResult::Deployed {
                space: Space::Forest
            })
        ));

        // Verify worker was placed and wood gained
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(game.public.players[0].supply.wood, 3);

        // The after-worker triggers should have run (e.g., B108 Oven Firing Boy if present)
        // Since we don't have B108, just verify the framework executed without error.
    }

    #[test]
    fn test_deploy_undeployed_person_family_growth() {
        let mut game = setup_game();
        // Advance to round 7 and reveal Stage 2 round card FamilyGrowthWithRoom
        game.public.round = 7;
        game.public
            .revealed
            .push(crate::model::RoundCard::FamilyGrowthWithRoom);
        // Ensure player 0 has at least 3 rooms for family growth (2 -> 3)
        game.public.players[0].farm[0].tile = crate::model::Tile::Room;
        game.public.players[0].farm[1].tile = crate::model::Tile::Room;
        game.public.players[0].farm[2].tile = crate::model::Tile::Room;

        // Deploy a person to FamilyGrowthWithRoom
        let result =
            deploy_undeployed_person(&mut game, 0, Space::FamilyGrowthWithRoom, Detail::None);
        assert!(matches!(
            result,
            Ok(DeployUndeployedPersonResult::Deployed {
                space: Space::FamilyGrowthWithRoom
            })
        ));

        // Verify worker was placed
        assert_eq!(game.public.workers_placed[0], 1);

        // Verify family grew from 2 to 3
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].newborns, 1);
    }

    #[test]
    fn test_deploy_undeployed_person_multiple_deployments() {
        let mut game = setup_game();

        // First deployment
        let result1 = deploy_undeployed_person(&mut game, 0, Space::Forest, Detail::None);
        assert!(matches!(
            result1,
            Ok(DeployUndeployedPersonResult::Deployed { .. })
        ));
        assert_eq!(game.public.workers_placed[0], 1);

        // Second deployment (player has 2 family members)
        let result2 = deploy_undeployed_person(&mut game, 0, Space::ClayPit, Detail::None);
        assert!(matches!(
            result2,
            Ok(DeployUndeployedPersonResult::Deployed { .. })
        ));
        assert_eq!(game.public.workers_placed[0], 2);

        // Third deployment should fail (no more undeployed persons)
        let result3 = deploy_undeployed_person(&mut game, 0, Space::ReedBank, Detail::None);
        assert!(matches!(
            result3,
            Ok(DeployUndeployedPersonResult::NoUndeployedPersons)
        ));
    }
}
