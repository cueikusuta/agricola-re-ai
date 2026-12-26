// C028 教師机 (Teacher's Desk) - per-card definition (Issue #3715).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::model::{Good, Space};

/// Returns the CardDefinition for C028 教師机 (Teacher's Desk).
///
/// The ledger row (`data/bga-card-base-ledger.csv`, `card_text`) is
/// authoritative: a minor improvement costing wood 1 with prerequisite 職業1
/// and 0 printed points. Each use of the printed 「大きい進歩」 (Major
/// Improvement) or 「家の建て直し」 (House Redevelopment) action space may pay
/// 1 food to play 1 occupation from hand. 「農場の再開発」
/// (`Space::FarmRedevelopment`) is a different action space and never triggers
/// the card, so it is deliberately absent from the effect's `spaces` list even
/// though it also performs a renovation.
///
/// The shared after-worker occupation offer (`CardEffect::
/// AfterWorkerSpacePlaceWoodPlayOccupation`, introduced for B028 林学教育) is
/// used only as decision transport; `card_events::worker` and
/// `model::pending_resume` carry a C028-specific branch that charges C028's
/// fixed food fee instead of B028's wood return plus free play, mirroring the
/// D028 書き机 branch (which charges a replacement food occupation cost).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C028".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation {
                spaces: vec![Space::MajorImprovement, Space::HouseRedevelopment],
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
    use crate::model::{Config, Game, Good, Improvement, Player, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::space_use_extra_action_ops::{
        evaluate_c028_teachers_desk, C028_OCCUPATION_FOOD_COST,
    };

    const PREREQ_OCC: &str = "C028_SCEN_OCC_PREREQ";
    const HAND_OCC: &str = "C028_SCEN_OCC_HAND";
    const ALT_OCC: &str = "C028_SCEN_OCC_ALT";

    fn scenario_occupation(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            // Zero printed cost keeps the scenario on the printed effect: the
            // only food C028 itself may charge for is its own fee.
            cost: vec![],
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
        if id == "C028" {
            card_definition()
        } else if id.starts_with("C028_SCEN_OCC_") {
            scenario_occupation(id)
        } else {
            scenario_minor(id)
        }
    }

    /// Synthetic zero-cost cards keep the scenario independent of the real deal
    /// pool while still exercising the production worker dispatcher, pending
    /// resume, zone move, and occupation-play payment path.
    fn c028_game(players: usize, seed: u64) -> Game {
        let mut hands = vec![Vec::new(); players];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                let id = if seat == 0 {
                    match offset {
                        0 => PREREQ_OCC.to_owned(),
                        1 => HAND_OCC.to_owned(),
                        2 => ALT_OCC.to_owned(),
                        _ => format!("C028_SCEN_OCC_FILL_{offset}"),
                    }
                } else {
                    format!("C028_SCEN_OCC_{seat}_{offset}")
                };
                hand.push(id);
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                hand.push(if seat == 0 && offset == 0 {
                    "C028".to_owned()
                } else {
                    format!("C028_SCEN_MIN_{seat}_{offset}")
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
        set.validate(players).expect("C028 scenario set validates");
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
        .expect("C028 scenario game setup")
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

    /// Reveal one round card on the board. `public.round` is pinned to the
    /// revealed count so the engine's round/revealed invariant keeps holding.
    fn reveal_round_card(game: &mut Game, round_card: RoundCard) {
        game.hidden_round_deck.retain(|card| *card != round_card);
        if !game.public.revealed.contains(&round_card) {
            game.public.revealed.push(round_card);
        }
        game.public.round = game.public.revealed.len() as u8;
    }

    /// C028 itself and its single printed prerequisite occupation are already in
    /// play; the owner still holds two playable occupations, so one real Major
    /// Improvement / House Redevelopment action leads straight to the offer.
    fn ready_game(players: usize, seed: u64) -> Game {
        let mut game = c028_game(players, seed);
        for card_id in ["C028", PREREQ_OCC] {
            give_played_card(&mut game, 0, card_id);
        }
        game.public.players[0].supply.food = 20;
        game
    }

    fn assert_c028_offer(game: &Game, space: Space) {
        let pending = game.pending.as_ref().expect("C028 must pause");
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                source_card: "C028".to_owned(),
                trigger_space: space,
            }
        );
    }

    fn resolve(game: &mut Game, detail: Option<Detail>) -> Transition {
        game.resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
            detail,
        })
        .expect("C028 resolution succeeds")
    }

    fn buy_fireplace(game: &mut Game) -> Transition {
        game.public.players[0].supply.clay = 2;
        let detail = Detail::Buy { improvement: Improvement::Fireplace2, instant_bake: 0 };
        let action = Action { space: Space::MajorImprovement, detail };
        game.apply_with_decisions(action).expect("the purchase is legal")
    }

    fn renovate(game: &mut Game, space: Space) -> Transition {
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.reed = 1;
        let detail = Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        };
        let action = Action { space, detail };
        game.apply_with_decisions(action).expect("the renovation is legal")
    }

    #[test]
    fn c028_definition_matches_the_ledger_row() {
        let definition = card_definition();
        assert_eq!(definition.id, "C028");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::Prerequisite { rule },
                CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces },
            ] => {
                assert_eq!(*rule, CardRequirement::MinimumOccupations(1));
                // 農場の再開発 (FarmRedevelopment) is not a printed trigger.
                assert_eq!(spaces, &vec![Space::MajorImprovement, Space::HouseRedevelopment]);
            }
            other => panic!("unexpected C028 effects: {other:?}"),
        }
    }

    #[test]
    fn c028_prerequisite_requires_one_played_occupation() {
        let set = CardSet {
            definitions: vec![card_definition(), scenario_occupation(PREREQ_OCC)],
        };
        let mut hand = vec!["C028".to_owned()];
        let mut player = Player::new(0, 0);
        player.supply.wood = 1;

        let result = crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            "C028",
            CardKind::MinorImprovement,
            1,
            0,
        );
        assert!(result.is_err(), "zero occupations must not satisfy 職業1");
        assert_eq!(player.supply.wood, 1);
        assert!(!player.played_cards.iter().any(|id| id == "C028"));

        player.played_cards.push(PREREQ_OCC.to_owned());
        crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            "C028",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("one occupation satisfies the C028 prerequisite");
        assert_eq!(player.supply.wood, 0);
        assert!(player.played_cards.iter().any(|id| id == "C028"));
    }

    #[test]
    fn c028_is_collected_once_and_reachable_through_the_default_registry() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == "C028")
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external("C028")
            .expect("C028 must be registered");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    #[test]
    fn c028_helper_matches_the_printed_spaces() {
        let accepted = evaluate_c028_teachers_desk(Space::MajorImprovement, 2, true).unwrap();
        assert!(accepted.triggered);
        assert_eq!(accepted.food_spent, C028_OCCUPATION_FOOD_COST);
        assert_eq!(accepted.remaining_food, 1);
        let house = evaluate_c028_teachers_desk(Space::HouseRedevelopment, 2, true).unwrap();
        assert!(house.triggered);
        assert!(house.extra_occupation_granted);
        // Only the printed 「大きい進歩」/「家の建て直し」 spaces trigger.
        let farm = evaluate_c028_teachers_desk(Space::FarmRedevelopment, 2, true).unwrap();
        assert!(!farm.triggered);
        assert_eq!(farm.food_spent, 0);
        let short = evaluate_c028_teachers_desk(Space::MajorImprovement, 0, true);
        assert_eq!(short, Err("C028 requires 1 food"));
    }

    #[test]
    fn c028_accept_on_major_improvement_charges_one_food() {
        let mut game = ready_game(2, 101);
        reveal_round_card(&mut game, RoundCard::MajorImprovement);
        assert!(matches!(buy_fireplace(&mut game), Transition::Paused(_)));
        assert_c028_offer(&game, Space::MajorImprovement);
        let food_before = game.public.players[0].supply.food;
        let accept = Detail::PlayOccupation { card_id: HAND_OCC.to_owned() };

        assert_eq!(resolve(&mut game, Some(accept)), Transition::Completed);
        let spent = food_before - C028_OCCUPATION_FOOD_COST;
        assert_eq!(game.public.players[0].supply.food, spent);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == HAND_OCC));
        assert!(!game.cards.hands[0].iter().any(|id| id == HAND_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn c028_accept_on_house_redevelopment_charges_the_same_food() {
        let mut game = ready_game(3, 102);
        reveal_round_card(&mut game, RoundCard::HouseRedevelopment);
        let renovated = renovate(&mut game, Space::HouseRedevelopment);
        assert!(matches!(renovated, Transition::Paused(_)));
        assert_c028_offer(&game, Space::HouseRedevelopment);
        let food_before = game.public.players[0].supply.food;
        let accept = Detail::PlayOccupation { card_id: ALT_OCC.to_owned() };

        assert_eq!(resolve(&mut game, Some(accept)), Transition::Completed);
        let spent = food_before - C028_OCCUPATION_FOOD_COST;
        assert_eq!(game.public.players[0].supply.food, spent);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ALT_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn c028_decline_changes_nothing() {
        let mut game = ready_game(2, 103);
        reveal_round_card(&mut game, RoundCard::MajorImprovement);
        assert!(matches!(buy_fireplace(&mut game), Transition::Paused(_)));
        assert_c028_offer(&game, Space::MajorImprovement);
        let food_before = game.public.players[0].supply.food;
        let played_before = game.public.players[0].played_cards.clone();

        assert_eq!(resolve(&mut game, None), Transition::Completed);
        assert_eq!(game.public.players[0].supply.food, food_before);
        assert_eq!(game.public.players[0].played_cards, played_before);
        assert!(game.cards.hands[0].iter().any(|id| id == HAND_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn c028_insufficient_food_does_not_open_an_offer() {
        let mut game = ready_game(2, 104);
        reveal_round_card(&mut game, RoundCard::MajorImprovement);
        game.public.players[0].supply.food = 0;

        assert_eq!(buy_fireplace(&mut game), Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.food, 0);
        assert!(game.cards.hands[0].iter().any(|id| id == HAND_OCC));
        assert!(!game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == HAND_OCC));
    }

    #[test]
    fn c028_does_not_trigger_on_farm_redevelopment() {
        let mut game = ready_game(2, 105);
        reveal_round_card(&mut game, RoundCard::FarmRedevelopment);

        // 農場の再開発 also renovates, but it is not a printed C028 trigger.
        let renovated = renovate(&mut game, Space::FarmRedevelopment);
        assert_eq!(renovated, Transition::Completed);
        assert!(!game.has_pending());
        assert!(game.cards.hands[0].iter().any(|id| id == ALT_OCC));
    }
}
