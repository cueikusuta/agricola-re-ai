//! Tier-2 representative worker-placement contracts (Issue #1710).
//!
//! The literal Cargo filter selects this doctest by its `tier-2.rs` filename.
//! It exercises all three representatives through the public engine API:
//!
//! ```
//! use agricola_re_ai::cards::{
//!     card_set_for_game, play, verified_band_a_cards, verified_band_b_cards,
//!     verified_band_e_cards, CardEffect, CardKind, PassiveRule,
//! };
//! use agricola_re_ai::engine::{Action, Detail};
//! use agricola_re_ai::model::{
//!     pasture_border, Animal, Config, Game, Pasture, RoundCard, Space, Tile,
//! };
//! use agricola_re_ai::pending::{PendingKind, Transition};
//! use agricola_re_ai::worker_placement_ops::can_play_e021_sheep_rug;
//!
//! fn game(seed: u64, owner: &[&str], opponent: &[&str]) -> Game {
//!     let set = card_set_for_game(2, true);
//!     for id in owner.iter().chain(opponent) { assert!(set.definition(id).is_some()); }
//!     let mut hands = vec![Vec::new(); 2];
//!     hands[0].extend(owner.iter().map(|id| (*id).to_owned()));
//!     hands[1].extend(opponent.iter().map(|id| (*id).to_owned()));
//!     for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
//!         let mut available = set.definitions.iter().filter(|card| card.kind == kind
//!             && !owner.contains(&card.id.as_str()) && !opponent.contains(&card.id.as_str()));
//!         for hand in &mut hands {
//!             let count = hand.iter().filter(|id|
//!                 set.definition(id).is_some_and(|card| card.kind == kind)).count();
//!             hand.extend(available.by_ref().take(7 - count).map(|card| card.id.clone()));
//!         }
//!     }
//!     Game::with_cards_and_hands_with_start_player(
//!         Config { players: 2, seed, ..Config::default() }, set, hands, 0,
//!     ).unwrap()
//! }
//! fn simple(space: Space) -> Action { Action { space, detail: Detail::None } }
//! fn minor(id: &str) -> Action {
//!     Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: id.into() } }
//! }
//! fn occupation(space: Space, id: &str) -> Action {
//!     Action { space, detail: Detail::PlayOccupation { card_id: id.into() } }
//! }
//!
//! assert!(verified_band_a_cards().iter().any(|card| card.id == "A028"
//!     && card.effects.iter().any(|effect| matches!(effect,
//!         CardEffect::Passive { rule: PassiveRule::IgnoreOccupationLessons }))));
//! assert!(verified_band_b_cards().iter().any(|card| card.id == "B094"
//!     && card.effects.contains(&CardEffect::StockProtectorFencing { wood: 2 })));
//! assert!(verified_band_e_cards().iter().any(|card| card.id == "E021"
//!     && card.effects.iter().any(|effect| matches!(effect,
//!         CardEffect::Passive { rule: PassiveRule::SleepingCornerWishForChildren }))));
//! assert!(can_play_e021_sheep_rug(3).is_err());
//! assert_eq!(can_play_e021_sheep_rug(4), Ok(3));
//!
//! let mut forest_school = game(1710, &["A028", "B094", "B111"], &["B122"]);
//! play(&forest_school.card_set, &mut forest_school.cards.hands[0],
//!     &mut forest_school.public.players[0], "B094", CardKind::Occupation, 1, 0).unwrap();
//! forest_school.public.players[0].supply.wood = 1;
//! forest_school.public.players[0].supply.clay = 1;
//! forest_school.apply(minor("A028")).unwrap();
//! forest_school.public.players[0].supply.food = 0;
//! forest_school.public.players[0].supply.wood = 1;
//! forest_school.public.players[1].supply.food = 0;
//! forest_school.apply(occupation(Space::Lessons, "B122")).unwrap();
//! assert!(forest_school.legal_spaces().contains(&Space::Lessons));
//! forest_school.apply(occupation(Space::Lessons, "B111")).unwrap();
//! assert_eq!(forest_school.public.players[0].supply.wood, 0);
//! assert_eq!(forest_school.public.space_occupants.get(&Space::Lessons), Some(&2));
//! forest_school.validate().unwrap();
//!
//! let mut fencing = (1..200).map(|seed| game(seed, &["B094"], &[]))
//!     .find(|game| game.public.revealed == vec![RoundCard::Fencing]).unwrap();
//! fencing.apply(occupation(Space::Lessons, "B094")).unwrap();
//! fencing.apply(simple(Space::DayLaborer)).unwrap();
//! fencing.apply(simple(Space::Forest)).unwrap();
//! fencing.apply(simple(Space::Fishing)).unwrap();
//! assert_eq!(fencing.public.round, 2);
//! assert_eq!(fencing.public.players[0].supply.wood, 3);
//! assert_eq!(fencing.fence_hints().available_wood, 5);
//! let action = Action { space: Space::Fencing, detail: Detail::Fence { pastures: vec![vec![2]] } };
//! let Transition::Paused(offer) = fencing.apply_with_decisions(action).unwrap() else {
//!     panic!("Stock Protector should offer the remaining person");
//! };
//! assert!(matches!(offer.kind, PendingKind::Custom { ref source_card, .. } if source_card == "B094"));
//! assert_eq!(fencing.public.players[0].supply.wood, 1);
//!
//! let mut sheep_rug = game(1710, &["E021"], &[]);
//! let player = &mut sheep_rug.public.players[0];
//! let cells = vec![2, 3];
//! for &cell in &cells { player.farm[cell].tile = Tile::Pasture { id: 0 }; }
//! player.fences = pasture_border(&cells);
//! player.pastures.push(Pasture { id: 0, cells, animal: Some(Animal::Sheep), quantity: 4 });
//! sheep_rug.apply(minor("E021")).unwrap();
//! assert_eq!(sheep_rug.public.players[0].animal_count(Animal::Sheep), 3);
//! assert!(sheep_rug.public.players[0].has_sleeping_corner);
//! let index = sheep_rug.hidden_round_deck.iter()
//!     .position(|card| *card == RoundCard::FamilyGrowthNoRoom).unwrap();
//! sheep_rug.hidden_round_deck.swap(index, 2);
//! while sheep_rug.public.round < 12 { sheep_rug.start_round().unwrap(); }
//! sheep_rug.apply(simple(Space::DayLaborer)).unwrap();
//! sheep_rug.apply(simple(Space::FamilyGrowthNoRoom)).unwrap();
//! assert!(sheep_rug.legal_spaces().contains(&Space::FamilyGrowthNoRoom));
//! sheep_rug.apply(simple(Space::FamilyGrowthNoRoom)).unwrap();
//! assert_eq!(sheep_rug.public.space_occupants.get(&Space::FamilyGrowthNoRoom), Some(&2));
//! assert_eq!(sheep_rug.public.players[0].family, 3);
//! sheep_rug.validate().unwrap();
//! ```

#[cfg(test)]
mod tests {
    use agricola_re_ai::cards::{
        card_set_for_game, verified_band_a_cards, verified_band_b_cards, verified_band_e_cards,
        CardKind, CardSet,
    };
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::{
        pasture_border, Animal, Config, Game, Pasture, RoundCard, Space, Tile,
    };
    use agricola_re_ai::worker_placement_ops::WorkerTokenKind;

    fn target_set(players: usize) -> CardSet {
        let mut definitions = card_set_for_game(players, true).definitions;
        for card in verified_band_a_cards()
            .into_iter()
            .chain(verified_band_b_cards())
            .chain(verified_band_e_cards())
            .filter(|card| matches!(card.id.as_str(), "A028" | "B094" | "B111" | "B122" | "E021"))
        {
            if !definitions
                .iter()
                .any(|definition| definition.id == card.id)
            {
                definitions.push(card);
            }
        }
        CardSet { definitions }
    }

    fn game(players: usize, targets: &[&str], opponent: &[&str]) -> Game {
        let set = target_set(players);
        let mut hands = vec![Vec::new(); players];
        hands[0].extend(targets.iter().map(|id| (*id).to_owned()));
        hands[1].extend(opponent.iter().map(|id| (*id).to_owned()));
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set.definitions.iter().filter(|card| {
                card.kind == kind
                    && !targets.contains(&card.id.as_str())
                    && !opponent.contains(&card.id.as_str())
            });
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
                players,
                seed: 1710,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    fn simple(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn play_occupation(space: Space, card_id: &str) -> Action {
        Action {
            space,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        }
    }

    fn play_minor(card_id: &str) -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: card_id.to_owned(),
            },
        }
    }

    fn reveal_at(game: &mut Game, target: RoundCard, round: u8) {
        assert!(!game.public.revealed.contains(&target));
        let index = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == target)
            .unwrap();
        let destination = RoundCard::ALL.len() - usize::from(round);
        assert_eq!(game.hidden_round_deck[destination].stage(), target.stage());
        game.hidden_round_deck.swap(index, destination);
        while game.public.round < round {
            game.start_round().unwrap();
        }
        assert_eq!(game.public.revealed[usize::from(round) - 1], target);
    }

    fn set_sheep(game: &mut Game, quantity: u32) {
        let player = &mut game.public.players[0];
        let cells = vec![2, 3];
        for &cell in &cells {
            player.farm[cell].tile = Tile::Pasture { id: 0 };
        }
        player.fences = pasture_border(&cells);
        player.pastures = vec![Pasture {
            id: 0,
            cells,
            animal: Some(Animal::Sheep),
            quantity,
        }];
    }

    fn play_e021(game: &mut Game) {
        set_sheep(game, 4);
        game.apply(play_minor("E021")).unwrap();
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(game.public.players[0].card_points, 1);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "E021"));
    }

    fn add_room(game: &mut Game, player: usize) {
        game.public.players[player].farm[1].tile = Tile::Room;
    }

    #[test]
    fn e021_plays_through_meeting_place_only_with_four_sheep_and_pays_one() {
        let mut game = game(2, &["E021"], &[]);
        set_sheep(&mut game, 3);
        let before = game.save_json().unwrap();
        assert!(game.apply(play_minor("E021")).is_err());
        assert_eq!(game.save_json().unwrap(), before);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert!(game.cards.hands[0].iter().any(|id| id == "E021"));

        play_e021(&mut game);
        assert!(!game.cards.hands[0].iter().any(|id| id == "E021"));
        assert!(game.public.players[0].has_sleeping_corner);
        game.validate().unwrap();
    }

    #[test]
    fn e021_shares_both_wish_spaces_with_other_players_and_records_the_second_worker() {
        for (target, round) in [
            (RoundCard::FamilyGrowthWithRoom, 5),
            (RoundCard::FamilyGrowthNoRoom, 12),
        ] {
            let mut game = game(2, &["E021"], &[]);
            play_e021(&mut game);
            reveal_at(&mut game, target, round);
            if target == RoundCard::FamilyGrowthWithRoom {
                add_room(&mut game, 0);
                add_room(&mut game, 1);
            } else {
                assert_eq!(game.public.players[0].rooms(), 2);
            }
            game.apply(simple(Space::DayLaborer)).unwrap();
            assert_eq!(game.public.active_player, 1);
            let space = Space::from(target);
            game.apply(simple(space)).unwrap();
            assert_eq!(game.public.active_player, 0);
            assert!(game.legal_spaces().contains(&space));
            assert_eq!(game.public.space_occupants.get(&space), Some(&1));
            assert_eq!(game.public.space_occupant_owner.get(&space), Some(&1));

            game.apply(simple(space)).unwrap();
            assert_eq!(game.public.players[0].family, 3);
            assert_eq!(game.public.players[0].newborns, 1);
            assert_eq!(game.public.workers_placed[0], 2);
            assert_eq!(game.public.space_occupants.get(&space), Some(&2));
            let occupants = game.public.space_occupancy_ledger.occupants_of(space);
            assert_eq!(
                occupants
                    .iter()
                    .map(|token| token.player)
                    .collect::<Vec<_>>(),
                vec![1, 0]
            );
            assert_eq!(occupants[0].kind, WorkerTokenKind::RegularFamily);
            assert_eq!(occupants[1].kind, WorkerTokenKind::RegularFamily);
            assert!(!occupants[0].ignored_occupancy);
            assert!(occupants[1].ignored_occupancy);
            game.validate().unwrap();
        }
    }

    #[test]
    fn e021_does_not_reenter_its_own_wish_or_ignore_unrelated_occupancy() {
        for (target, round) in [
            (RoundCard::FamilyGrowthWithRoom, 5),
            (RoundCard::FamilyGrowthNoRoom, 12),
        ] {
            let mut game = game(2, &["E021"], &[]);
            play_e021(&mut game);
            reveal_at(&mut game, target, round);
            if target == RoundCard::FamilyGrowthWithRoom {
                add_room(&mut game, 0);
            }
            let space = Space::from(target);
            game.apply(simple(space)).unwrap();
            game.apply(simple(Space::DayLaborer)).unwrap();
            assert_eq!(game.public.active_player, 0);
            assert!(!game.legal_spaces().contains(&space));
            let before = game.save_json().unwrap();
            assert!(game.apply(simple(space)).is_err());
            assert_eq!(game.save_json().unwrap(), before);

            let mut other = game.clone();
            other.public.active_player = 1;
            other.apply(simple(Space::Forest)).unwrap();
            assert_eq!(other.public.active_player, 0);
            assert!(!other.legal_spaces().contains(&Space::Forest));
            let before = other.save_json().unwrap();
            assert!(other.apply(simple(Space::Forest)).is_err());
            assert_eq!(other.save_json().unwrap(), before);
        }
    }

    #[test]
    fn e021_without_the_card_does_not_share_urgent_wish() {
        let mut game = game(2, &["E021"], &[]);
        reveal_at(&mut game, RoundCard::FamilyGrowthNoRoom, 12);
        game.apply(simple(Space::DayLaborer)).unwrap();
        game.apply(simple(Space::FamilyGrowthNoRoom)).unwrap();
        assert_eq!(game.public.active_player, 0);
        assert!(!game.legal_spaces().contains(&Space::FamilyGrowthNoRoom));
        assert!(game.apply(simple(Space::FamilyGrowthNoRoom)).is_err());
    }

    #[test]
    fn a028_ignores_other_lessons_occupants_and_pays_occupation_fees_with_wood() {
        for (players, space, fee) in [(2, Space::Lessons, 1), (3, Space::ExtraLessons, 2)] {
            let mut game = game(players, &["A028", "B094", "B111"], &["B122"]);
            agricola_re_ai::cards::play(
                &game.card_set,
                &mut game.cards.hands[0],
                &mut game.public.players[0],
                "B094",
                CardKind::Occupation,
                1,
                0,
            )
            .unwrap();
            assert!(game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B094"));
            game.public.players[0].supply.wood = 1;
            game.public.players[0].supply.clay = 1;
            game.apply(play_minor("A028")).unwrap();
            assert_eq!(game.public.players[0].supply.wood, 0);
            assert_eq!(game.public.players[0].supply.clay, 0);
            game.public.players[0].supply.food = 0;
            game.public.players[0].supply.wood = fee;
            game.public.players[1].supply.food = if players == 3 { 2 } else { 0 };
            assert_eq!(game.public.active_player, 1);
            game.apply(play_occupation(space, "B122")).unwrap();
            assert_eq!(game.public.players[1].supply.food, 0);
            if players == 3 {
                game.apply(simple(Space::DayLaborer)).unwrap();
            }
            assert_eq!(game.public.active_player, 0);
            assert!(game.legal_spaces().contains(&space));
            game.apply(play_occupation(space, "B111")).unwrap();
            assert!(game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B111"));
            assert_eq!(game.public.players[0].supply.food, 0);
            assert_eq!(game.public.players[0].supply.wood, 0);
            assert_eq!(game.public.space_occupants.get(&space), Some(&2));
            assert_eq!(
                game.public.space_occupancy_ledger.occupants_of(space)[1].player,
                0
            );
            game.validate().unwrap();
        }
    }

    #[test]
    fn a028_does_not_ignore_ordinary_occupied_spaces() {
        let mut game = game(2, &["A028"], &[]);
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.clay = 1;
        game.apply(play_minor("A028")).unwrap();
        game.apply(simple(Space::Forest)).unwrap();
        assert_eq!(game.public.active_player, 0);
        assert!(!game.legal_spaces().contains(&Space::Forest));
        let before = game.save_json().unwrap();
        assert!(game.apply(simple(Space::Forest)).is_err());
        assert_eq!(game.save_json().unwrap(), before);
    }
}
