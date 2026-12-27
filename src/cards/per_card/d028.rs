// D028 書き机 (Writing Desk) - per-card definition (Issue #3064).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::model::{Good, Space};

/// Returns the CardDefinition for D028 書き机 (Writing Desk).
///
/// The ledger row is authoritative: a minor improvement costing wood 1, with
/// prerequisite 職業2 and 1 printed point. Each use of either Lessons space
/// optionally pays food 2 as the occupation cost to play one additional
/// occupation. The existing after-worker occupation-offer effect is used only
/// as decision transport; `card_events::worker` and `model::pending_resume`
/// have a D028-specific branch that pays food 2 instead of B028's wood return
/// and free play. The replacement-cost play helper follows the B003/Moonshine
/// rule that 「職業コストとして…」 replaces the selected occupation's printed
/// base cost rather than adding to it.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D028".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation {
                spaces: vec![Space::Lessons, Space::ExtraLessons],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::space_use_extra_action_ops::{
        evaluate_d028_writing_desk, D028_OCCUPATION_FOOD_COST,
    };

    const PREREQ_A: &str = "D028_SCEN_OCC_PREREQ_A";
    const PREREQ_B: &str = "D028_SCEN_OCC_PREREQ_B";
    const LESSONS_OCC: &str = "D028_SCEN_OCC_LESSONS";
    const PAID_OCC: &str = "D028_SCEN_OCC_PAID";

    fn scenario_occupation(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            // PAID_OCC deliberately has a nonzero printed cost. D028 must
            // replace it with food 2, not charge food 2 in addition to it.
            cost: if id == PAID_OCC {
                vec![(Good::Food, 1)]
            } else {
                vec![]
            },
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn scenario_minor(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn definition_for(id: &str) -> CardDefinition {
        if id == "D028" {
            card_definition()
        } else if id.starts_with("D028_SCEN_OCC_") {
            scenario_occupation(id)
        } else {
            scenario_minor(id)
        }
    }

    /// Synthetic zero-cost/one-cost cards keep the scenario independent of the
    /// real deal pool while still exercising the production worker dispatcher,
    /// pending resume, zone move, and occupation-play payment path.
    fn d028_game(players: usize, seed: u64) -> Game {
        let mut hands = vec![Vec::new(); players];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                let id = if seat == 0 {
                    match offset {
                        0 => PREREQ_A.to_owned(),
                        1 => PREREQ_B.to_owned(),
                        2 => LESSONS_OCC.to_owned(),
                        3 => PAID_OCC.to_owned(),
                        _ => format!("D028_SCEN_OCC_FILL_{offset}"),
                    }
                } else {
                    format!("D028_SCEN_OCC_{seat}_{offset}")
                };
                hand.push(id);
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                hand.push(if seat == 0 && offset == 0 {
                    "D028".to_owned()
                } else {
                    format!("D028_SCEN_MIN_{seat}_{offset}")
                });
            }
        }
        let mut definitions = Vec::new();
        for hand in &hands {
            for id in hand {
                definitions.push(definition_for(id));
            }
        }
        let set = CardSet { definitions };
        set.validate(players).expect("D028 scenario set validates");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("D028 scenario game setup")
    }

    fn give_played_card(game: &mut Game, player: usize, card_id: &str) {
        let points = game
            .card_set
            .definition(card_id)
            .map(|card| card.points)
            .unwrap_or(0);
        for hand in &mut game.cards.hands {
            if let Some(position) = hand.iter().position(|id| id == card_id) {
                hand.remove(position);
                break;
            }
        }
        if let Some(position) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(position);
        }
        game.public.players[player]
            .played_cards
            .push(card_id.to_owned());
        game.public.players[player].card_points += points;
    }

    /// D028 itself and its two printed prerequisite occupations are already in
    /// play. The owner still has the Lessons occupation and the paid target in
    /// hand, so one real Lessons action leads directly to the D028 offer.
    fn ready_game(players: usize, seed: u64) -> Game {
        let mut game = d028_game(players, seed);
        for card_id in ["D028", PREREQ_A, PREREQ_B] {
            give_played_card(&mut game, 0, card_id);
        }
        game.public.players[0].supply.food = 20;
        game
    }

    fn use_lessons(game: &mut Game, space: Space) -> Transition {
        game.apply_with_decisions(Action {
            space,
            detail: Detail::PlayOccupation {
                card_id: LESSONS_OCC.to_owned(),
            },
        })
        .expect("the initial Lessons occupation play is legal")
    }

    fn assert_d028_offer(game: &Game, space: Space) {
        let pending = game.pending.as_ref().expect("D028 must pause");
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                source_card: "D028".to_owned(),
                trigger_space: space,
            }
        );
    }

    fn resolve(game: &mut Game, detail: Option<Detail>) -> Transition {
        game.resolve_pending_and_resume(
            PendingResolution::AfterWorkerPlaceWoodPlayOccupation { detail },
        )
        .expect("D028 resolution succeeds")
    }

    #[test]
    fn d028_definition_matches_the_ledger_row() {
        let definition = card_definition();
        assert_eq!(definition.id, "D028");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 1);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::Prerequisite { rule },
                CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces },
            ] => {
                assert_eq!(*rule, CardRequirement::MinimumOccupations(2));
                assert_eq!(spaces, &vec![Space::Lessons, Space::ExtraLessons]);
            }
            other => panic!("unexpected D028 effects: {other:?}"),
        }
    }

    #[test]
    fn d028_prerequisite_requires_two_occupations() {
        let set = CardSet {
            definitions: vec![
                card_definition(),
                scenario_occupation(PREREQ_A),
                scenario_occupation(PREREQ_B),
            ],
        };
        let mut hand = vec!["D028".to_owned()];
        let mut player = Player::new(0, 0);
        player.supply.wood = 1;
        player.played_cards.push(PREREQ_A.to_owned());

        let result = crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            "D028",
            CardKind::MinorImprovement,
            1,
            0,
        );
        assert!(result.is_err(), "one occupation must not satisfy 職業2");
        assert_eq!(player.supply.wood, 1);
        assert!(!player.played_cards.iter().any(|id| id == "D028"));

        player.played_cards.push(PREREQ_B.to_owned());
        crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            "D028",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("two occupations satisfy the D028 prerequisite");
        assert_eq!(player.supply.wood, 0);
        assert!(player.played_cards.iter().any(|id| id == "D028"));
    }

    #[test]
    fn d028_is_collected_once_and_reachable_through_the_default_registry() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == "D028")
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external("D028")
            .expect("D028 must be registered");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    #[test]
    fn d028_helper_covers_both_lessons_spaces_and_boundaries() {
        for space in [Space::Lessons, Space::ExtraLessons] {
            let accepted = evaluate_d028_writing_desk(space, 2, true).unwrap();
            assert!(accepted.triggered);
            assert!(accepted.extra_occupation_granted);
            assert_eq!(accepted.food_spent, D028_OCCUPATION_FOOD_COST);
            assert_eq!(accepted.remaining_food, 0);

            let declined = evaluate_d028_writing_desk(space, 2, false).unwrap();
            assert!(declined.triggered);
            assert!(!declined.extra_occupation_granted);
            assert_eq!(declined.food_spent, 0);
            assert_eq!(declined.remaining_food, 2);
        }
        let other_space = evaluate_d028_writing_desk(Space::Forest, 2, true).unwrap();
        assert!(!other_space.triggered);
        assert_eq!(other_space.food_spent, 0);
        assert_eq!(
            evaluate_d028_writing_desk(Space::Lessons, 1, true),
            Err("D028 requires 2 food")
        );
    }

    #[test]
    fn d028_accept_on_lessons_replaces_the_printed_occupation_cost() {
        let mut game = ready_game(2, 101);
        assert!(matches!(use_lessons(&mut game, Space::Lessons), Transition::Paused(_)));
        assert_d028_offer(&game, Space::Lessons);
        let food_before = game.public.players[0].supply.food;

        assert_eq!(
            resolve(
                &mut game,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].supply.food, food_before - 2);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
        assert!(!game.cards.hands[0].iter().any(|id| id == PAID_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn d028_accept_on_extra_lessons_uses_the_same_replacement_cost() {
        let mut game = ready_game(3, 102);
        assert!(matches!(use_lessons(&mut game, Space::ExtraLessons), Transition::Paused(_)));
        assert_d028_offer(&game, Space::ExtraLessons);
        let food_before = game.public.players[0].supply.food;

        assert_eq!(
            resolve(
                &mut game,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].supply.food, food_before - 2);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn d028_decline_changes_nothing() {
        let mut game = ready_game(2, 103);
        assert!(matches!(use_lessons(&mut game, Space::Lessons), Transition::Paused(_)));
        assert_d028_offer(&game, Space::Lessons);
        let food_before = game.public.players[0].supply.food;
        let played_before = game.public.players[0].played_cards.clone();

        assert_eq!(resolve(&mut game, None), Transition::Completed);
        assert_eq!(game.public.players[0].supply.food, food_before);
        assert_eq!(game.public.players[0].played_cards, played_before);
        assert!(game.cards.hands[0].iter().any(|id| id == PAID_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn d028_insufficient_food_does_not_open_an_offer() {
        let mut game = ready_game(2, 104);
        // The initial zero-cost occupation still pays the normal Lessons fee
        // of 1, leaving less than D028's replacement food cost of 2.
        game.public.players[0].supply.food = 1;
        assert_eq!(use_lessons(&mut game, Space::Lessons), Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.food, 0);
        assert!(game.cards.hands[0].iter().any(|id| id == PAID_OCC));
        assert!(!game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
    }
}
