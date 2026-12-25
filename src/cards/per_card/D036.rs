// D036 品種登録 (Breed Registry) - per-card definition (Issue #2799).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ScoreBonusRule,
};
use crate::model::Animal;

/// Returns the CardDefinition for D036 品種登録 (Breed Registry).
///
/// Minor improvement, no cost, 0 printed points. Printed prerequisite
/// 「羊なし」 (ledger `prerequisite` column, spec `no_sheep`): playable only
/// while the owner keeps no sheep. Printed body (ledger `card_text`): at
/// scoring time, if the player has gained at most 2 sheep excluding those
/// obtained in the breeding phase, and has never converted sheep to food
/// during the game, gain 3 bonus points.
///
/// The whole-game bookkeeping lives in the engine, not on this definition:
/// sheep taken from a market space increment
/// `Player::sheep_gained_excluding_breeding` and cooking there sets
/// `Player::sheep_converted_to_food` (src/engine/animals.rs, anytime.rs),
/// while breeding-phase births flow through another path and stay untracked.
/// The scoring rule itself is the shared `ScoreBonusRule::SheepLimitAndNeverCooked`
/// in `src/cards/scoring.rs`.
/// Spec: data/bga-card-specs/D036.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D036".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            // 「羊なし」: no sheep in stock at play time (fewer than one).
            CardEffect::Prerequisite {
                rule: CardRequirement::AnimalCountLess {
                    animal: Animal::Sheep,
                    number: 1,
                },
            },
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::SheepLimitAndNeverCooked,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        end_game_bonus, play, CardEffect, CardKind, CardRequirement, CardSet, ScoreBonusRule,
    };
    use crate::model::{Animal, Pasture, Player};

    fn set_with_d036() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    #[test]
    fn d036_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "D036");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "no printed cost");
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![
                // 「羊なし」 prerequisite, expressed with the existing
                // strict-upper-bound vocabulary (fewer than 1 sheep).
                CardEffect::Prerequisite {
                    rule: CardRequirement::AnimalCountLess {
                        animal: Animal::Sheep,
                        number: 1,
                    },
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::SheepLimitAndNeverCooked,
                },
            ]
        );
    }

    #[test]
    fn d036_scores_three_only_within_the_sheep_limit() {
        let set = set_with_d036();
        let mut p = Player::new(0, 0);
        p.played_cards = vec!["D036".into()];
        p.sheep_gained_excluding_breeding = 2;
        assert_eq!(end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)), 3);
        p.sheep_gained_excluding_breeding = 3;
        assert_eq!(end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)), 0, "three sheep forfeits it");
        p.sheep_gained_excluding_breeding = 1;
        p.sheep_converted_to_food = true;
        assert_eq!(end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)), 0, "cooking sheep forfeits it");
    }

    #[test]
    fn d036_sheep_used_in_an_ordinary_harvest_forfeits_the_bonus_and_replays() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::model::{Config, Game, RoundCard, Space};

        fn work(game: &mut Game, player: usize, space: Space, detail: Detail) {
            assert_eq!(game.public.active_player, player);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).expect("legal work");
        }

        let set = card_set_for_game(2, true);
        assert!(set.definition("D036").is_some(), "normal two-player pool");
        let mut hands = vec![vec!["D036".to_owned()], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut cards = set
                .definitions
                .iter()
                .filter(|card| card.id != "D036" && card.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                hand.extend(cards.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let (config, mut game) = (1..=128)
            .find_map(|seed| {
                let config = Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                };
                let game = Game::with_cards_and_hands_with_start_player(
                    config.clone(),
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .expect("valid ordinary deal");
                (game.public.revealed.as_slice() == [RoundCard::MajorImprovement]
                    && game.hidden_round_deck.last() == Some(&RoundCard::SheepMarket))
                .then_some((config, game))
            })
            .expect("first-stage deck with major improvement, then sheep");

        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D036".to_owned(),
            },
        );
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::ReedBank, Detail::None);
        assert_eq!(game.public.round, 2);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        assert_eq!(game.public.animal_accumulations[&Space::SheepMarket], 1);
        work(
            &mut game,
            1,
            Space::SheepMarket,
            Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, 1)),
        );
        work(
            &mut game,
            0,
            Space::MajorImprovement,
            Detail::Buy {
                improvement: crate::model::Improvement::Fireplace2,
                instant_bake: 0,
            },
        );
        work(&mut game, 1, Space::Forest, Detail::None);
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.animal_accumulations[&Space::SheepMarket], 1);
        work(
            &mut game,
            0,
            Space::SheepMarket,
            Detail::Animals(AnimalPlan {
                pet: true,
                ..AnimalPlan::discard_all(Animal::Sheep, 0)
            }),
        );
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::ReedBank, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.food, 2);
        assert_eq!(game.public.players[0].sheep_gained_excluding_breeding, 1);
        assert_eq!(end_game_bonus(&set, crate::score::ScoringInput::new(&game.public.players[0], game.cards.hands[0].len())), 3);

        for cook in [false, true] {
            let mut branch = game.clone();
            let first = if cook { Space::Forest } else { Space::DayLaborer };
            let other = if cook { Space::ReedBank } else { Space::Forest };
            work(&mut branch, 0, first, Detail::None);
            work(&mut branch, 1, other, Detail::None);
            work(&mut branch, 0, Space::ClayPit, Detail::None);
            work(&mut branch, 1, Space::Fishing, Detail::None);
            assert_eq!(branch.public.round, 5, "ordinary R4 harvest completed");

            let assert_result = |game: &Game| {
                let player = &game.public.players[0];
                assert_eq!(player.animal_count(Animal::Sheep), u32::from(!cook));
                assert_eq!(player.sheep_gained_excluding_breeding, 1);
                assert_eq!(player.begging, 0);
                assert_eq!(player.sheep_converted_to_food, cook);
                assert!(!game.public.players[1].sheep_converted_to_food);
                assert_eq!(
                    crate::score::score_with_cards(crate::score::ScoringInput::new(player, 0), &set).categories["card_bonus"],
                    if cook { 0 } else { 3 }
                );
            };
            assert_result(&branch);
            let restored = Game::load_json(&branch.save_json().expect("save")).expect("load");
            assert_result(&restored);
            let replay = Game::replay_with_setup_and_start_player(
                config.clone(),
                set.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.log.events,
            )
            .expect("replay without the saved player state");
            assert_result(&replay);
        }
    }

    #[test]
    fn d036_scores_nothing_while_unplayed() {
        let set = set_with_d036();
        let mut p = Player::new(0, 0);
        p.sheep_gained_excluding_breeding = 0;
        assert_eq!(end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)), 0);
    }

    #[test]
    fn d036_plays_only_without_sheep() {
        let set = set_with_d036();
        // 「羊なし」: a lone sheep in a pasture blocks the play.
        let mut blocked = Player::new(0, 0);
        blocked.pastures.push(Pasture {
            id: 0,
            cells: vec![2],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        let mut hand = vec!["D036".to_owned()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut blocked,
                "D036",
                CardKind::MinorImprovement,
                1,
                0
            )
            .is_err(),
            "one sheep in stock must block the play"
        );
        assert_eq!(hand, vec!["D036".to_owned()], "the card stays in hand");
        assert!(blocked.played_cards.is_empty());

        // With no sheep the play succeeds and the card moves to the played
        // area, where the end-game bonus later applies.
        let mut free = Player::new(0, 0);
        let mut hand = vec!["D036".to_owned()];
        play(
            &set,
            &mut hand,
            &mut free,
            "D036",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("no sheep in stock allows the play");
        assert!(hand.is_empty());
        assert_eq!(free.played_cards, vec!["D036".to_owned()]);
    }
}
