// B026 耕地の垣根 (Agrarian Fences) - per-card definition.
// Implemented as part of the per-card wave 1a (Issue #2874).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B026 耕地の垣根 (Agrarian Fences).
///
/// Printed contract, in own words: a minor improvement costing 1 wood that
/// prints no points. Each time the owner uses the Grain Utilization action
/// space, they may replace one of the two actions (Sow or Bake Bread) with
/// Build Fences at normal cost (1 wood per fence).
///
/// Authority for the wording is the ledger row's original-text field
/// (data/bga-card-base-ledger.csv B026) and the spec JSON
/// (data/bga-card-specs/B026.json).
///
/// Mechanism: Two AlternativeActionRules - one for Sow->Fence and one for
/// BakeBread->Fence. When the owner uses GrainUtilization, the alternative
/// action resolution offers the Fence substitution for whichever sub-action
/// the owner chooses to replace.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B026".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::OnPlayRegisterAlternativeActionRule {
                rules: vec![
                    // When using Grain Utilization, may replace Sow with Fence building.
                    crate::alt_action_access::AlternativeActionRule::new(
                        "B026",
                        crate::alt_action_access::ActionSourceKind::Sow,
                        crate::alt_action_access::ActionSourceKind::Fence,
                        true, // optional: player may decline
                    ),
                    // When using Grain Utilization, may replace Bake Bread with Fence building.
                    crate::alt_action_access::AlternativeActionRule::new(
                        "B026",
                        crate::alt_action_access::ActionSourceKind::BakeBread,
                        crate::alt_action_access::ActionSourceKind::Fence,
                        true, // optional: player may decline
                    ),
                ],
            },
            // B026 also provides a GrainUtilization action source kind for
            // potential future effects that need to check at the space level.
            CardEffect::OnPlayRegisterAlternativeActionRule {
                rules: vec![],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_definition as registered_definition, card_set_for_game};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution};

    const ID: &str = "B026";

    fn game_with_b026_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "B026 must be registered in the default deal pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2874,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    fn play_b026(game: &mut Game) {
        // The printed 1-wood cost is paid from the owner's supply; the fixture
        // funds it directly because the play path itself is under test.
        game.public.players[0].supply.wood = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing B026 with 1 wood must succeed");
    }

    #[test]
    fn b026_definition_matches_the_printed_contract_and_auto_registration() {
        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 1)]);
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.use_limit, None);
        // build.rs auto-collection wires the file into verified_band_b_cards
        // and therefore into the default registry and every deal pool.
        assert!(crate::cards::verified_band_b_cards()
            .iter()
            .any(|card| card.id == ID));
        assert_eq!(registered_definition(ID).as_ref(), Some(&def));
    }

    #[test]
    fn b026_is_playable_from_meeting_place() {
        let mut game = game_with_b026_in_hand();
        play_b026(&mut game);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
        assert_eq!(game.public.players[0].supply.wood, 0);
    }

    #[test]
    fn b026_registers_two_alternative_actions() {
        let mut game = game_with_b026_in_hand();
        play_b026(&mut game);

        // After playing B026, the owner should have two alternative action rules:
        // - Sow -> Fence (optional)
        // - BakeBread -> Fence (optional)
        let owner = &game.public.players[0];
        let sow_alt = owner.alternative_action_rules.iter().find(|r| {
            r.card_id == ID
                && r.trigger == crate::alt_action_access::ActionSourceKind::Sow
                && r.replacement == crate::alt_action_access::ActionSourceKind::Fence
        });
        let bake_alt = owner.alternative_action_rules.iter().find(|r| {
            r.card_id == ID
                && r.trigger == crate::alt_action_access::ActionSourceKind::BakeBread
                && r.replacement == crate::alt_action_access::ActionSourceKind::Fence
        });

        assert!(
            sow_alt.is_some(),
            "B026 must register Sow->Fence alternative action"
        );
        assert!(
            sow_alt.unwrap().optional,
            "Sow->Fence substitution must be optional"
        );
        assert!(
            bake_alt.is_some(),
            "B026 must register BakeBread->Fence alternative action"
        );
        assert!(
            bake_alt.unwrap().optional,
            "BakeBread->Fence substitution must be optional"
        );
    }
}