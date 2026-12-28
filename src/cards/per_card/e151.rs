// E151 分娩看護師 (Delivery Nurse).  The card is free and stays in the
// played area.  Its once-per-game no-room Wish-for-Children exception is
// wired at the engine's checked worker boundary, like E092, rather than as an
// on-play event.
use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E151".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        // The effect is an action-space exception, not an on-play effect.
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, RoundCard, Space};
    use crate::registry::{build_default_registry, CardPool};

    const CARD: &str = "E151";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E151.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E151.json"
    ));

    fn new_game() -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 3597,
                additional_action_space_enabled: true,
            },
            card_set_for_game(4, true),
        )
        .expect("E151 scenario game");
        game.public.start_player = 0;
        game.public.active_player = 0;
        game
    }

    fn move_card_to_hand(game: &mut Game, seat: usize) {
        if game.cards.hands[seat].iter().any(|id| id == CARD) {
            return;
        }
        if let Some(index) = game.cards.undealt.iter().position(|id| id == CARD) {
            let id = game.cards.undealt.remove(index);
            game.cards.hands[seat].push(id);
            return;
        }
        for hand_index in 0..game.cards.hands.len() {
            if let Some(index) = game.cards.hands[hand_index]
                .iter()
                .position(|id| id == CARD)
            {
                let id = game.cards.hands[hand_index].remove(index);
                game.cards.hands[seat].push(id);
                return;
            }
        }
        panic!("E151 must be present in the scenario card partition");
    }

    fn seat_played_card(game: &mut Game, seat: usize) {
        if game.public.players[seat].played_cards.iter().any(|id| id == CARD) {
            return;
        }
        if let Some(index) = game.cards.undealt.iter().position(|id| id == CARD) {
            let id = game.cards.undealt.remove(index);
            game.public.players[seat].played_cards.push(id);
            return;
        }
        for hand_index in 0..game.cards.hands.len() {
            if let Some(index) = game.cards.hands[hand_index]
                .iter()
                .position(|id| id == CARD)
            {
                let id = game.cards.hands[hand_index].remove(index);
                game.public.players[seat].played_cards.push(id);
                return;
            }
        }
        panic!("E151 must be present in the scenario card partition");
    }

    fn give_all_animals(game: &mut Game, seat: usize) {
        // Unfenced stables are valid on empty farm cells and make the three
        // animal types visible to Player::animal_count without adding
        // pasture/fence geometry to this focused engine fixture.
        for (cell, kind) in [1, 2, 3]
            .into_iter()
            .zip([Animal::Sheep, Animal::Boar, Animal::Cattle])
        {
            game.public.players[seat].farm[cell].stable = true;
            game.public.players[seat].farm[cell].stable_animal = Some(kind);
        }
    }

    fn reveal(game: &mut Game, card: RoundCard) {
        if game.public.revealed.contains(&card) {
            return;
        }
        let index = game
            .hidden_round_deck
            .iter()
            .position(|candidate| *candidate == card)
            .expect("round card must remain in the hidden deck");
        let card = game.hidden_round_deck.remove(index);
        game.public.revealed.push(card);
        game.public.round = game.public.revealed.len() as u8;
    }

    fn reveal_until_round(game: &mut Game, target: u8) {
        while game.public.round < target {
            let card = game.hidden_round_deck.pop().expect("round deck");
            game.public.revealed.push(card);
            game.public.round += 1;
        }
    }

    fn prepared_game() -> Game {
        let mut game = new_game();
        seat_played_card(&mut game, 0);
        give_all_animals(&mut game, 0);
        game
    }

    fn take(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    #[test]
    fn e151_definition_registration_and_deal_pool_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.effects.is_empty());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        let registry = build_default_registry().expect("default registry");
        let registered = registry.get_by_external(CARD).expect("E151 registry entry");
        assert_eq!(registered.to_card_definition(), definition);
        let card_id = registry.card_id(CARD).expect("E151 card id");
        for players in 2..=4 {
            assert_eq!(
                card_set_for_game(players, true).definition(CARD),
                Some(&definition)
            );
            let pool = CardPool::new(&registry, players);
            assert!(
                pool.contains(card_id),
                "E151 must join the {players}-player deal pool"
            );
        }
        assert_eq!(registry.digest(), build_default_registry().unwrap().digest());
    }

    #[test]
    fn e151_spec_and_json_test_contract_match() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E151 spec JSON");
        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E151 test JSON");
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test ids")
            .iter()
            .map(|id| id.as_str().expect("spec test id"))
            .collect();
        let test_ids: Vec<&str> = tests["cases"]
            .as_array()
            .expect("JSON test cases")
            .iter()
            .map(|case| case["id"].as_str().expect("JSON test id"))
            .collect();
        assert_eq!(spec_ids, test_ids);
        assert_eq!(spec["review"]["implementation_status"], "tested");
        let spaces = spec["effects"][0]["conditions"][1]["params"]["spaces"]
            .as_array()
            .expect("Wish space scope");
        assert!(spaces.iter().any(|space| space == "basic_wish_for_children"));
        assert!(spaces.iter().any(|space| space == "modest_wish_for_children"));
        assert!(spaces.iter().any(|space| space == "urgent_wish_for_children"));
    }

    #[test]
    fn e151_play_is_free_and_moves_to_played_area() {
        let mut game = new_game();
        move_card_to_hand(&mut game, 0);
        let food = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("free E151 occupation play");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        assert_eq!(game.public.players[0].supply.food, food);
        assert_eq!(game.public.players[0].card_points, 0);
    }

    #[test]
    fn e151_basic_wish_spends_exception_only_for_housing_full_growth() {
        let mut game = prepared_game();
        reveal(&mut game, RoundCard::FamilyGrowthWithRoom);
        assert!(game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
        assert!(!game.public.card_uses_game.contains_key(CARD));
        game.validate_action(&take(Space::FamilyGrowthWithRoom))
            .expect("read-only E151 action validation");
        assert!(
            !game.public.card_uses_game.contains_key(CARD),
            "validation and legal-space projection must not spend E151"
        );
        game.apply(take(Space::FamilyGrowthWithRoom))
            .expect("E151 no-room Basic Wish growth");
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].newborns, 1);
        assert_eq!(game.public.card_uses_game.get(CARD), Some(&1));
    }

    #[test]
    fn e151_ordinary_growth_with_effective_room_does_not_consume_exception() {
        let mut game = prepared_game();
        // Raw rooms are full, but the extra housing capacity makes ordinary
        // growth legal.  This must follow the ordinary path, not E151.
        game.public.players[0].extra_housing = 1;
        reveal(&mut game, RoundCard::FamilyGrowthWithRoom);
        game.apply(take(Space::FamilyGrowthWithRoom))
            .expect("ordinary growth with effective housing");
        assert_eq!(game.public.players[0].family, 3);
        assert!(!game.public.card_uses_game.contains_key(CARD));

        // Carry the resulting ledger into a genuinely housing-full position:
        // the exception must still be available if ordinary growth did not
        // consume it.
        let mut later = prepared_game();
        later.public.card_uses_game = game.public.card_uses_game.clone();
        reveal(&mut later, RoundCard::FamilyGrowthWithRoom);
        later
            .apply(take(Space::FamilyGrowthWithRoom))
            .expect("E151 remains available after ordinary growth");
        assert_eq!(later.public.card_uses_game.get(CARD), Some(&1));
    }

    #[test]
    fn e151_once_per_game_does_not_block_ordinary_growth() {
        let mut used = prepared_game();
        used.public.card_uses_game.insert(CARD.to_owned(), 1);
        reveal(&mut used, RoundCard::FamilyGrowthWithRoom);
        assert!(!used.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
        assert!(used.validate_action(&take(Space::FamilyGrowthWithRoom)).is_err());
        assert!(used.apply(take(Space::FamilyGrowthWithRoom)).is_err());
        assert_eq!(used.public.card_uses_game.get(CARD), Some(&1));

        let mut ordinary = prepared_game();
        ordinary.public.card_uses_game.insert(CARD.to_owned(), 1);
        ordinary.public.players[0].extra_housing = 1;
        reveal(&mut ordinary, RoundCard::FamilyGrowthWithRoom);
        ordinary
            .apply(take(Space::FamilyGrowthWithRoom))
            .expect("used E151 does not disable ordinary growth");
        assert_eq!(ordinary.public.players[0].family, 3);
        assert_eq!(ordinary.public.card_uses_game.get(CARD), Some(&1));
    }

    #[test]
    fn e151_requires_all_three_animal_types() {
        let mut game = new_game();
        seat_played_card(&mut game, 0);
        for (cell, kind) in [1, 2]
            .into_iter()
            .zip([Animal::Sheep, Animal::Boar])
        {
            game.public.players[0].farm[cell].stable = true;
            game.public.players[0].farm[cell].stable_animal = Some(kind);
        }
        reveal(&mut game, RoundCard::FamilyGrowthWithRoom);
        assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
        assert!(game.apply(take(Space::FamilyGrowthWithRoom)).is_err());
        assert!(!game.public.card_uses_game.contains_key(CARD));
    }

    #[test]
    fn e151_modest_wish_preserves_round_five_gate() {
        let mut early = prepared_game();
        reveal_until_round(&mut early, 4);
        assert!(early.apply(take(Space::ModestFamilyGrowth)).is_err());
        assert!(!early.public.card_uses_game.contains_key(CARD));

        let mut ready = prepared_game();
        reveal_until_round(&mut ready, 5);
        ready
            .apply(take(Space::ModestFamilyGrowth))
            .expect("E151 Modest Wish growth from round five");
        assert_eq!(ready.public.players[0].family, 3);
        assert_eq!(ready.public.card_uses_game.get(CARD), Some(&1));
    }

    #[test]
    fn e151_urgent_wish_ordinary_growth_does_not_consume_exception() {
        let mut game = prepared_game();
        reveal(&mut game, RoundCard::FamilyGrowthNoRoom);
        assert!(game.legal_spaces().contains(&Space::FamilyGrowthNoRoom));
        game.apply(take(Space::FamilyGrowthNoRoom))
            .expect("ordinary Urgent Wish growth");
        assert_eq!(game.public.players[0].family, 3);
        assert!(!game.public.card_uses_game.contains_key(CARD));
    }

    #[test]
    fn e151_real_saved_game_use_must_match_logged_replay() {
        use crate::engine::AnimalPlan;
        use Space::*;
        let set = card_set_for_game(2, true);
        assert_eq!(set.definition(CARD), Some(&card_definition()));
        let mut hands = vec![vec![CARD.to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|d| d.kind == kind && d.id != CARD);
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
                seed: 3597,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.apply(Action {
            space: Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap();
        for space in [Fishing, Forest, ReedBank, Forest, Fishing] {
            game.apply(take(space)).unwrap();
        }
        game.apply(Action {
            space: FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![1, 2, 3],
            },
        })
        .unwrap();
        game.apply(take(ReedBank)).unwrap();

        while !game.public.card_uses_game.contains_key(CARD) {
            assert!(game.public.round <= 12);
            assert_eq!(game.public.active_player, 0);
            for (fallback, rival) in [(DayLaborer, Fishing), (ReedBank, ClayPit)] {
                let mut action = take(fallback);
                if let Some((space, animal, cell)) = [
                    (SheepMarket, Animal::Sheep, 1),
                    (PigMarket, Animal::Boar, 2),
                    (CattleMarket, Animal::Cattle, 3),
                ]
                .into_iter()
                .find(|(space, animal, _)| {
                    game.public.players[0].animal_count(*animal) == 0
                        && game.legal_spaces().contains(space)
                        && game.public.animal_accumulations.get(space).copied().unwrap_or(0) > 0
                }) {
                    let count = game.public.animal_accumulations[&space];
                    let mut plan = AnimalPlan::discard_all(animal, count - 1);
                    plan.to_stables = vec![cell];
                    action = Action {
                        space,
                        detail: Detail::Animals(plan),
                    };
                } else if [Animal::Sheep, Animal::Boar, Animal::Cattle]
                    .into_iter()
                    .all(|animal| game.public.players[0].animal_count(animal) == 1)
                    && game.legal_spaces().contains(&FamilyGrowthWithRoom)
                {
                    action = take(FamilyGrowthWithRoom);
                }
                game.apply(action).unwrap();
                if game.public.card_uses_game.contains_key(CARD) {
                    break;
                }
                game.apply(take(rival)).unwrap();
            }
        }
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.card_uses_game.get(CARD), Some(&1));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
        let mut forged = game.clone();
        assert_eq!(forged.public.card_uses_game.remove(CARD), Some(1));
        assert_eq!(forged.state_hash(), game.state_hash());
        assert_ne!(forged.integrity_hash(), game.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E151 game use"), "{error}");
    }
}
