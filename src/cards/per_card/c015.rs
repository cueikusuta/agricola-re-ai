// C015 猟師の囲い (Trellis) — Issue #2255.
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "C015".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite { rule: CardRequirement::MinimumOccupations(2) },
            CardEffect::BeforeWorkerSpaceBuildFences { space: Space::PigMarket },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_set_for_game, CardEffect};
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Config, Game, RoundCard};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    fn game(wood: u32) -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition("C015").is_some());
        let mut game = Game::with_cards(
            Config { players: 2, seed: 0xC015, additional_action_space_enabled: false },
            set,
        ).expect("C015 game");
        if !game.public.revealed.contains(&RoundCard::PigMarket) {
            game.public.revealed.push(RoundCard::PigMarket);
        }
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("C015".into());
        game.public.players[0].supply.wood = wood;
        game.public.animal_accumulations.insert(Space::PigMarket, 1);
        game
    }

    fn pig_action() -> Action {
        Action {
            space: Space::PigMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        }
    }

    #[test]
    fn c015_definition_matches_ledger() {
        let card = card_definition();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(matches!(card.effects[0], CardEffect::Prerequisite { rule: CardRequirement::MinimumOccupations(2) }));
        assert!(matches!(card.effects[1], CardEffect::BeforeWorkerSpaceBuildFences { space: Space::PigMarket }));
    }

    #[test]
    fn c015_fence_build_resolves_before_pig_market_consumes() {
        let mut game = game(15);
        let transition = game.apply_with_decisions(pig_action()).expect("Pig Market offer");
        assert!(matches!(transition, Transition::Paused(_)));
        assert_eq!(game.public.animal_accumulations.get(&Space::PigMarket), Some(&1));
        assert!(matches!(game.pending().map(|p| &p.kind), Some(PendingKind::GrantedAction { source_card, action: crate::turn_flow_ops::GrantedActionKind::BuildFences, .. }) if source_card == "C015"));

        let done = game.resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::Fence { pastures: vec![vec![14]] }),
        }).expect("fence then Pig Market");
        assert_eq!(done, Transition::Completed);
        assert!(!game.public.players[0].fences.is_empty());
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
        assert_eq!(game.public.animal_accumulations.get(&Space::PigMarket), Some(&0));
    }

    #[test]
    fn c015_space_use_completes_even_if_fence_is_declined() {
        let mut game = game(15);
        assert!(matches!(game.apply_with_decisions(pig_action()).unwrap(), Transition::Paused(_)));
        let done = game.resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None }).unwrap();
        assert_eq!(done, Transition::Completed);
        assert!(game.public.players[0].fences.is_empty());
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
    }

    #[test]
    fn c015_no_legal_fence_means_no_trigger_and_space_use_completes() {
        let mut game = game(0);
        assert_eq!(game.apply_with_decisions(pig_action()).unwrap(), Transition::Completed);
        assert!(game.public.players[0].fences.is_empty());
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
    }
}
