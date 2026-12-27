// Bumper Crop shares C072's field phase in dispatch/play.rs.
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E025".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumGrainFields(2),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{all_per_card_definitions, verified_basic_card_set};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, Space, Tile};
    use crate::pending::Transition;

    #[test]
    fn e025_requires_two_grain_fields_and_harvests_only_the_owner_once() {
        let mut set = verified_basic_card_set(2).unwrap();
        let card = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == "E025")
            .unwrap();
        assert_eq!(card.points, 1);
        assert!(card.cost.is_empty());
        set.definitions.push(card);
        let mut hands = vec![vec!["E025".to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let assigned = hands.clone();
            let mut remaining = set.definitions.iter().filter(|card| {
                card.kind == kind && !assigned.iter().flatten().any(|id| id == &card.id)
            });
            for hand in &mut hands {
                let filled = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    remaining
                        .by_ref()
                        .take(7 - filled)
                        .map(|card| card.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 25,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E025".into(),
            },
        };
        let field = |crop, remaining| Tile::Field {
            crop: Some(crop),
            remaining,
        };
        for player in &mut game.public.players {
            player.farm[1].tile = field(Crop::Grain, 3);
            player.farm[2].tile = field(Crop::Vegetable, 2);
        }
        assert!(game.validate_action(&action).is_err());
        game.public.players[0].farm[3].tile = field(Crop::Grain, 2);
        game.public.players[0].supply.clay = 2;
        assert!(matches!(
            game.apply_with_decisions(action).unwrap(),
            Transition::Completed
        ));
        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == "E025"));
        assert_eq!(owner.supply.grain, 2);
        assert_eq!(owner.supply.vegetable, 1);
        assert_eq!(owner.farm[1].tile, field(Crop::Grain, 2));
        assert_eq!(owner.farm[2].tile, field(Crop::Vegetable, 1));
        assert_eq!(owner.farm[3].tile, field(Crop::Grain, 1));
        let other = &game.public.players[1];
        assert_eq!(other.farm[1].tile, field(Crop::Grain, 3));
        assert_eq!(other.farm[2].tile, field(Crop::Vegetable, 2));
    }
}
