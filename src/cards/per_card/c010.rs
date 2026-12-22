use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
};
use crate::model::Good;

/// C010 Bunk Beds (Corbarius): 1 wood; owns two major improvements.
/// The house fits a fifth person once there are four physical rooms.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "C010".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumMajorImprovements(2),
            },
            CardEffect::Passive {
                rule: PassiveRule::BunkBeds,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::{can_play, card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Improvement, Player, Space, Tile};

    fn work(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn play_bunk_beds() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C010".to_owned(),
            },
        }
    }

    fn buy(improvement: Improvement) -> Action {
        Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement,
                instant_bake: 0,
            },
        }
    }

    fn play_round(game: &mut Game, actions: Vec<Action>, reject_at_one_major: bool) {
        let round = game.public.round;
        let mut actions = actions.into_iter();
        while game.public.round == round {
            if game.public.active_player == 0 {
                if reject_at_one_major && game.public.players[0].improvements.len() == 1 {
                    let mut projected = game.clone();
                    assert!(projected.apply(play_bunk_beds()).is_err());
                    assert_eq!(projected.public, game.public);
                    assert_eq!(projected.cards, game.cards);
                }
                if let Some(action) = actions.next() {
                    game.apply(action).unwrap();
                    continue;
                }
            }
            let available = game.available_spaces();
            let space = [
                Space::DayLaborer,
                Space::Fishing,
                Space::GrainSeeds,
                Space::ReedBank,
                Space::ClayPit,
                Space::Forest,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .expect("neutral placement remains");
            game.apply(work(space)).unwrap();
        }
        assert!(actions.next().is_none());
    }

    #[test]
    fn c010_changes_only_the_housing_capacity_of_a_four_room_house() {
        let mut player = Player::new(0, 0);
        player.played_cards.push("C010".to_owned());
        for (cell, rooms, capacity) in [(1, 3, 3), (6, 4, 5), (2, 5, 5)] {
            player.farm[cell].tile = Tile::Room;
            assert_eq!(player.rooms(), rooms);
            assert_eq!(player.housing_capacity(), capacity);
            assert_eq!(
                crate::persistent_effects::effective_housing_capacity(&player, 8),
                capacity
            );
        }
    }

    #[test]
    fn c010_normal_game_two_majors_four_rooms_and_fifth_family_member() {
        for players in [2, 3, 4] {
            assert!(card_set_for_game(players, true)
                .definition("C010")
                .is_some());
        }
        let set = card_set_for_game(2, true);
        let mut hands = vec![vec!["C010".to_owned()], Vec::new()];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut remaining = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "C010");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let filled = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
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
                seed: 10,
                ..Config::default()
            },
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();

        // Separate counts matter: other played minor cards do not satisfy
        // the printed requirement, even with the wood ready.
        let mut player = game.public.players[0].clone();
        player.supply.wood = 1;
        player.improvements.push(Improvement::Fireplace2);
        player.played_cards.push(hands[0][1].clone());
        assert!(!can_play(
            &set,
            set.definition("C010").unwrap(),
            &player,
            5,
            0
        ));

        for space in [
            Space::ReedBank,
            Space::ClayPit,
            Space::ReedBank,
            Space::ReedBank,
        ] {
            play_round(&mut game, vec![work(Space::Forest), work(space)], false);
        }
        play_round(
            &mut game,
            vec![buy(Improvement::Fireplace2), work(Space::ClayPit)],
            true,
        );
        play_round(
            &mut game,
            vec![
                buy(Improvement::Fireplace3),
                Action {
                    space: Space::FarmExpansion,
                    detail: Detail::Build {
                        rooms: vec![1, 6],
                        stables: Vec::new(),
                    },
                },
            ],
            false,
        );
        assert_eq!(game.public.players[0].rooms(), 4);
        assert_eq!(game.effective_housing_capacity(0), 4);
        let wood_before = game.public.players[0].supply.wood;
        game.apply(play_bunk_beds()).unwrap();
        assert_eq!(game.public.players[0].supply.wood, wood_before - 1);
        assert_eq!(game.public.players[0].rooms(), 4);
        assert_eq!(game.effective_housing_capacity(0), 5);
        assert_eq!(game.effective_housing_capacity(1), 2);
        game.apply(work(Space::DayLaborer)).unwrap();
        play_round(&mut game, vec![work(Space::FamilyGrowthWithRoom)], false);
        play_round(&mut game, vec![work(Space::FamilyGrowthWithRoom)], false);
        assert_eq!(game.public.players[0].family, 4);

        let mut without_card = game.clone();
        without_card.public.players[0]
            .played_cards
            .retain(|id| id != "C010");
        assert_eq!(without_card.effective_housing_capacity(0), 4);
        assert_eq!(
            without_card
                .apply(work(Space::FamilyGrowthWithRoom))
                .unwrap_err(),
            "family growth not permitted"
        );
        game.apply(work(Space::FamilyGrowthWithRoom)).unwrap();
        assert_eq!(game.public.players[0].family, 5);
        assert_eq!(game.public.players[0].rooms(), 4);
        let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
        let replayed = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            set,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(restored.public, game.public);
        assert_eq!(replayed.public, game.public);
        assert_eq!(replayed.integrity_hash(), game.integrity_hash());
    }
}
