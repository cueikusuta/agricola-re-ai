// A081 一時保管庫 (Interim Storage), Issue #2851.
// The two clay spaces and the two quarries each share a deposit type.
// Only the owner collects the counters, in one round-start effect.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundFilter};
use crate::model::{Good, Space};

/// Returns the CardDefinition for A081 一時保管庫 (Interim Storage).
///
/// Minor improvement, cost 2 food, 0 printed points, no prerequisite.
/// Clay/reed/stone accumulation-space uses stack wood/clay/reed on the
/// card; the card empties into the owner's stock at the start of rounds
/// 7, 11 and 14.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A081".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::ClayPit,
                good: Good::Wood,
                amount: 1,
            },
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::Hollow,
                good: Good::Wood,
                amount: 1,
            },
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::ReedBank,
                good: Good::Clay,
                amount: 1,
            },
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::WesternQuarry,
                good: Good::Reed,
                amount: 1,
            },
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::EasternQuarry,
                good: Good::Reed,
                amount: 1,
            },
            CardEffect::StartRoundMoveAllFromCardInRounds {
                rounds: RoundFilter::new(vec![7, 11, 14]),
                goods: vec![Good::Wood, Good::Clay, Good::Reed],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{can_play, card_set_for_game};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Player};
    use crate::registry::{build_default_registry, EventKind};
    use std::collections::BTreeMap;

    const CARD: &str = "A081";

    #[test]
    fn a081_is_registered_for_both_events_and_all_player_counts() {
        let registry = build_default_registry().unwrap();
        let id = registry.card_id(CARD).unwrap();
        for event in [EventKind::WorkerPlaced, EventKind::RoundStart] {
            assert!(registry.event_candidates(event).contains(&id));
        }
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).unwrap();
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Food, 2)]);
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            let mut player = Player::new(0, 0);
            player.supply.set(Good::Food, 1);
            assert!(!can_play(&set, card, &player, 1, 0));
            player.supply.set(Good::Food, 2);
            assert!(can_play(&set, card, &player, 1, 0));
        }
    }

    fn game_with_a081_in_hand(players: usize) -> Game {
        let cards = card_set_for_game(players, true);
        let mut hands = vec![Vec::new(); players];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut source = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(source.by_ref().take(7 - reserved).map(|c| c.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .expect("game setup")
    }

    fn play_a081() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        }
    }

    fn played(players: usize) -> Game {
        let mut game = game_with_a081_in_hand(players);
        game.public.players[0].supply.set(Good::Food, 4);
        game.apply(play_a081()).unwrap();
        assert_eq!(game.public.players[0].supply.food, 2);
        assert!(stored(&game).is_empty());
        game
    }

    fn stored(game: &Game) -> BTreeMap<Good, u32> {
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get(CARD))
            .cloned()
            .unwrap_or_default()
    }

    fn place(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }

    #[test]
    fn a081_only_stores_goods_for_own_qualifying_placements() {
        let mut game = played(4);
        assert_eq!(game.public.active_player, 1);
        place(&mut game, Space::ReedBank);
        assert!(stored(&game).is_empty());

        // Both quarries are available by round 12. Each trial starts
        // with the owner acting first on an unoccupied board.
        while game.public.round < 12 {
            game.start_round().unwrap();
        }
        for (space, good) in [
            (Space::ClayPit, Good::Wood),
            (Space::Hollow, Good::Wood),
            (Space::ReedBank, Good::Clay),
            (Space::WesternQuarry, Good::Reed),
            (Space::EasternQuarry, Good::Reed),
        ] {
            let mut trial = game.clone();
            let before = trial.public.players[0].supply.get(good);
            place(&mut trial, space);
            assert_eq!(stored(&trial), BTreeMap::from([(good, 1)]), "{space:?}");
            assert_eq!(trial.public.players[0].supply.get(good), before);
        }
        place(&mut game, Space::Forest);
        assert!(stored(&game).is_empty());
    }

    fn stock(game: &Game, seat: usize) -> [u32; 3] {
        let supply = &game.public.players[seat].supply;
        [supply.wood, supply.clay, supply.reed]
    }

    #[test]
    fn a081_releases_whole_batches_only_at_rounds_7_11_14() {
        let mut game = played(2);
        place(&mut game, Space::ReedBank);
        place(&mut game, Space::ClayPit);
        assert_eq!(stored(&game), BTreeMap::from([(Good::Wood, 1)]));
        let other = stock(&game, 1);
        for round in 2..=14 {
            let before = stock(&game, 0);
            let held = stored(&game);
            game.start_round().unwrap();
            assert_eq!(game.public.round, round);
            assert_eq!(stock(&game, 1), other);
            let batch = match round {
                7 => [1, 0, 0],
                11 => [1, 2, 1],
                14 => [0, 0, 2],
                _ => [0, 0, 0],
            };
            if batch == [0, 0, 0] {
                assert_eq!(stored(&game), held);
            } else {
                assert!(stored(&game).is_empty());
            }
            let expected = [
                before[0] + batch[0],
                before[1] + batch[1],
                before[2] + batch[2],
            ];
            assert_eq!(stock(&game, 0), expected, "round {round}");

            // A deposit during a release round belongs to the next batch.
            match round {
                7 | 9 => place(&mut game, Space::ReedBank),
                8 => place(&mut game, Space::ClayPit),
                10 | 11 | 13 => place(&mut game, Space::WesternQuarry),
                _ => {}
            }
        }
    }

    #[test]
    fn a081_organic_saved_batch_must_match_logged_replay_and_release_once() {
        let mut game = game_with_a081_in_hand(2);
        assert_eq!(game.public.players[0].supply.food, 2);
        game.apply(play_a081()).unwrap();
        place(&mut game, Space::Fishing);
        place(&mut game, Space::ClayPit);
        assert_eq!(stored(&game), BTreeMap::from([(Good::Wood, 1)]));

        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
        for (seat, good, count) in [
            (0, Good::Wood, Some(99)),
            (0, Good::Wood, None),
            (1, Good::Wood, Some(1)),
            (0, Good::Food, Some(1)),
        ] {
            let mut forged = game.clone();
            let card = forged
                .public
                .card_accumulations
                .entry(seat)
                .or_default()
                .entry(CARD.into())
                .or_default();
            if let Some(count) = count {
                card.insert(good, count);
            } else {
                card.remove(&good);
            }
            assert_eq!(forged.state_hash(), game.state_hash());
            let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
            if seat == 1 {
                assert!(error.contains("unplayed card A081"), "{error}");
            } else {
                assert!(error.contains("saved A081 counters"), "{error}");
            }
        }

        game = Game::load_json(&saved).unwrap();
        place(&mut game, Space::DayLaborer);
        for round in 2..=13 {
            assert_eq!(game.public.round, round);
            assert_eq!(game.public.active_player, 0);
            place(&mut game, Space::ClayPit);
            place(&mut game, Space::Forest);
            let second = if game.legal_spaces().contains(&Space::WesternQuarry) {
                Space::WesternQuarry
            } else {
                Space::ReedBank
            };
            place(&mut game, second);
            let held = stored(&game);
            let before = stock(&game, 0);
            let opponent_before = stock(&game, 1);
            place(&mut game, Space::Fishing);
            assert_eq!(game.public.round, round + 1);
            assert_eq!(stock(&game, 1), opponent_before);
            if [7, 11, 14].contains(&(round + 1)) {
                assert!(!held.is_empty());
                assert_eq!(
                    stock(&game, 0),
                    [
                        before[0] + held.get(&Good::Wood).copied().unwrap_or(0),
                        before[1] + held.get(&Good::Clay).copied().unwrap_or(0),
                        before[2] + held.get(&Good::Reed).copied().unwrap_or(0),
                    ]
                );
                assert!(stored(&game).is_empty());
                assert_eq!(
                    Game::load_json(&game.save_json().unwrap()).unwrap().public,
                    game.public
                );
            } else {
                assert_eq!(stock(&game, 0), before);
                assert_eq!(stored(&game), held);
            }
        }
    }

    #[test]
    fn a081_empty_card_grants_nothing() {
        let mut game = played(2);
        let before = stock(&game, 0);
        while game.public.round < 14 {
            game.start_round().unwrap();
            assert_eq!(stock(&game, 0), before);
            assert!(stored(&game).is_empty());
        }
    }
}
