use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

// A live exception on the owner's growth placement, not an on-play effect.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E092".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space, Tile};

    #[test]
    fn e092_surround_growth_and_replay() {
        use Space::*;
        let set = card_set_for_game(2, true);
        assert_eq!(set.definition("E092"), Some(&super::card_definition()));
        let mut hands = vec![vec!["E092".to_string()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|d| d.kind == kind && d.id != "E092");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let fixed = seat == 0 && kind == CardKind::Occupation;
                hand.extend(pool.by_ref().take(if fixed { 6 } else { 7 }).map(|d| d.id.clone()));
            }
        }
        let config = Config {
            players: 2,
            seed: 2858,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(), set.clone(), hands.clone(), 0,
        ).unwrap();
        let take = |space| Action { space, detail: Detail::None };
        game.apply(Action {
            space: Lessons,
            detail: Detail::PlayOccupation { card_id: "E092".into() },
        }).unwrap();
        for (index, cell) in [1, 6, 11, 10].into_iter().enumerate() {
            if index != 0 {
                game.apply(take(DayLaborer)).unwrap();
            }
            game.apply(take(Fishing)).unwrap();
            game.apply(Action { space: Farmland, detail: Detail::Plow { cell } }).unwrap();
            game.apply(take(Forest)).unwrap();
        }
        while !game.public.revealed.contains(&crate::model::RoundCard::FamilyGrowthWithRoom) {
            assert!(game.public.round < 8);
            for space in [DayLaborer, Fishing, ReedBank, Forest] {
                game.apply(take(space)).unwrap();
            }
        }
        let growth = FamilyGrowthWithRoom;
        assert!(game.legal_spaces().contains(&growth));
        for cell in [1, 6, 10, 11] {
            let mut wrong = game.clone();
            wrong.public.players[0].farm.swap(cell, 2);
            assert!(!wrong.legal_spaces().contains(&growth));
            assert!(wrong.apply(take(growth)).is_err());
        }
        let mut missing = game.clone();
        missing.public.players[0].played_cards.clear();
        assert!(!missing.legal_spaces().contains(&growth));
        let mut larger = game.clone();
        larger.public.players[0].farm[2].tile = Tile::Room;
        larger.public.players[0].family = 3;
        assert!(!larger.legal_spaces().contains(&growth));
        let mut used = game.clone();
        used.public.card_uses_game.insert("E092".into(), 1);
        assert!(!used.legal_spaces().contains(&growth));
        assert!(used.apply(take(growth)).is_err());
        game.apply(take(growth)).unwrap();
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.card_uses_game["E092"], 1);
        let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, game.public);
        let replay = Game::replay_with_setup_and_start_player(
            config, set, Some(hands), Some(0), &game.log.events,
        ).unwrap();
        assert_eq!(replay.public, game.public);
    }

    #[test]
    fn e092_real_saved_game_use_must_match_logged_replay() {
        use Space::*;
        let set = card_set_for_game(2, true);
        assert_eq!(set.definition("E092"), Some(&super::card_definition()));
        let mut hands = vec![vec!["E092".to_string()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|d| d.kind == kind && d.id != "E092");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let fixed = seat == 0 && kind == CardKind::Occupation;
                hand.extend(
                    pool.by_ref()
                        .take(if fixed { 6 } else { 7 })
                        .map(|d| d.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2858,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let take = |space| Action {
            space,
            detail: Detail::None,
        };
        game.apply(Action {
            space: Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E092".into(),
            },
        })
        .unwrap();
        for (index, cell) in [1, 6, 11, 10].into_iter().enumerate() {
            if index != 0 {
                game.apply(take(DayLaborer)).unwrap();
            }
            game.apply(take(Fishing)).unwrap();
            game.apply(Action {
                space: Farmland,
                detail: Detail::Plow { cell },
            })
            .unwrap();
            game.apply(take(Forest)).unwrap();
        }
        while !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::FamilyGrowthWithRoom)
        {
            assert!(game.public.round < 8);
            for space in [DayLaborer, Fishing, ReedBank, Forest] {
                game.apply(take(space)).unwrap();
            }
        }
        let growth = FamilyGrowthWithRoom;
        assert!(game.legal_spaces().contains(&growth));
        game.apply(take(growth)).unwrap();
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.card_uses_game.get("E092"), Some(&1));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );

        let mut forged = game.clone();
        assert_eq!(forged.public.card_uses_game.remove("E092"), Some(1));
        assert_eq!(forged.state_hash(), game.state_hash());
        assert_ne!(forged.integrity_hash(), game.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E092 game use"), "{error}");
    }

}
