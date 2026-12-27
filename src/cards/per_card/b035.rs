// B035 装蹄刀 (Hook Knife) - per-card definition.
// Implemented as part of wave 1a (Issue #2876).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B035 装蹄刀 (Hook Knife).
///
/// Printed contract, in own words: a minor improvement costing 1 wood that
/// prints no points. When it enters play, it starts observing the owner's
/// sheep count. As soon as the owner keeps 9/8/7/6/5/5 or more sheep (by
/// player count 1/2/3/4/5/6), gain 2 bonus points once, immediately.
/// The bonus can be awarded at most once per game. Authority for the wording
/// is the ledger row's original-text field (data/bga-card-base-ledger.csv B035).
///
/// The player-count-dependent threshold uses the shared guard grammar
/// (`CardRequirement::MinimumPlayers` / `CardRequirement::MaximumPlayers`
/// runs). The `CardSet::projected_for_players` keeps only the run for the
/// game's player count at the game entry (src/model.rs setup), so the
/// acquisition scan that fires the effect sees one concrete threshold and
/// never needs a player count of its own.
///
/// The effect is `AfterAnimalAcquisitionBonusPoints`: the bonus points are
/// awarded after every animal acquisition (animal market, accumulation spaces,
/// card-granted placement, breeding births) and awarded at most once per game
/// through `Player::animal_acquisition_bonus_fired`. The points land in
/// `Player::animal_acquisition_bonus_points`.
///
/// Source decision: the threshold is evaluated on an acquisition AFTER the
/// card is in play only. Keeping 9 sheep before playing the knife does not
/// score retroactively, because the printed "as soon as" wording starts the
/// observation at play.
///
/// Reference: titanxxh/open-agricola (Apache-2.0) shared/cards/B/B035_HookKnife.ts
/// confirms the once-per-game guard is a per-card fired flag on the player,
/// and the printed 1-6-player table is card data, not code branches.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B035".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            // 1 player: 9 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumPlayers(1),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 9,
                points: 2,
                food: 0,
            },
            // 2 players: 8 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(2),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumPlayers(2),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 8,
                points: 2,
                food: 0,
            },
            // 3 players: 7 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumPlayers(3),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 7,
                points: 2,
                food: 0,
            },
            // 4 players: 6 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumPlayers(4),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 6,
                points: 2,
                food: 0,
            },
            // 5 and 6 players: 5 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(5),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 5,
                points: 2,
                food: 0,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::award_animal_acquisition_bonuses;
    use crate::cards::card_definition as registered_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind,
        CardRequirement, CardSet,
    };
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{pasture_border, Animal, Config, Game, Good, Pasture, Player, Space, Tile};

    fn b035_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    #[test]
    fn b035_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B035");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        // The raw definition keeps every printed player-count run. The
        // printed 9/8/7/6/5/5 table becomes five bonus arms: 5 and 6 players
        // share the value 5 behind one MinimumPlayers(5) run, and the
        // player-count projection still yields 5 at both counts.
        let thresholds: Vec<u32> = definition
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::AfterAnimalAcquisitionBonusPoints {
                    animal: Animal::Sheep,
                    threshold,
                    points: 2,
                    food: 0,
                } => Some(*threshold),
                _ => None,
            })
            .collect();
        assert_eq!(thresholds, vec![9, 8, 7, 6, 5]);
        let guard_runs: Vec<CardRequirement> = definition
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::Prerequisite { rule } => Some(rule.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            guard_runs,
            vec![
                CardRequirement::MaximumPlayers(1),
                CardRequirement::MinimumPlayers(2),
                CardRequirement::MaximumPlayers(2),
                CardRequirement::MinimumPlayers(3),
                CardRequirement::MaximumPlayers(3),
                CardRequirement::MinimumPlayers(4),
                CardRequirement::MaximumPlayers(4),
                CardRequirement::MinimumPlayers(5),
            ]
        );
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        // build.rs auto-collection wires the file into
        // all_per_card_definitions; the registry lookup must return
        // exactly this definition.
        assert_eq!(registered_definition("B035").as_ref(), Some(&definition));
    }

    #[test]
    fn b035_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must reach the registry through all_per_card_definitions().
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B035"));
    }

    /// A `CardSet` holding only B035, projected for `players` through the
    /// shared player-count guard grammar, so the other band cards' own guards
    /// (MinimumPlayers(3)/(4) cards that lose every effect at low counts) stay
    /// out of the way.
    fn b035_projected(players: usize) -> CardSet {
        let raw = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == "B035")
            .expect("B035 must be defined in src/cards/per_card/b035.rs");
        CardSet {
            definitions: vec![raw],
        }
        .projected_for_players(players)
        .expect("B035 projects for every printed player count")
    }

    /// The surviving sheep threshold after projection (exactly one run stays).
    fn b035_threshold(set: &CardSet) -> u32 {
        let card = set.definition("B035").expect("B035 in the projected set");
        let mut thresholds = Vec::new();
        for effect in &card.effects {
            if let CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: Animal::Sheep,
                threshold,
                points,
                food,
            } = effect
            {
                assert_eq!(*points, 2, "B035 pays two bonus points");
                assert_eq!(*food, 0, "B035 pays no food");
                thresholds.push(*threshold);
            }
        }
        assert_eq!(
            thresholds.len(),
            1,
            "exactly one sheep threshold survives the player-count projection"
        );
        thresholds[0]
    }

    #[test]
    fn b035_thresholds_follow_the_printed_player_count_table() {
        // Printed table: 9/8/7/6/5/5 sheep for 1/2/3/4/5/6 players.
        for (players, expected) in [(1usize, 9u32), (2, 8), (3, 7), (4, 6), (5, 5), (6, 5)] {
            assert_eq!(
                b035_threshold(&b035_projected(players)),
                expected,
                "B035 threshold at {players} players"
            );
        }
    }

    #[test]
    fn b035_is_reachable_in_the_two_player_pool_with_the_eight_sheep_threshold() {
        let set = card_set_for_game(2, true);
        let card = set
            .definition("B035")
            .expect("B035 joins the two-player registry pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)], "printed cost is 1 wood");
        assert_eq!(card.points, 0, "printed points are 0");
        assert_eq!(b035_threshold(&set), 8, "two-player threshold is 8 sheep");
    }

    /// The printed cost is 1 wood and the card is playable when it is
    /// affordable (and unplayable otherwise).
    #[test]
    fn b035_play_cost_is_one_wood() {
        let set = b035_set();
        let card = set.definition("B035").unwrap();

        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        assert!(can_play(&set, card, &p, 1, 0), "1 wood pays the cost");
        p.supply.wood = 0;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "without wood the play is illegal"
        );
    }

    fn b035_game(players: usize) -> Game {
        Game::with_cards(
            Config {
                seed: 7,
                // The animal-market acquisition route (the A153 scenario
                // shape) needs the additional action spaces on: AnimalMarket
                // is an extra space at every supported player count, so the
                // two-player threshold case exercises it with the flag on.
                additional_action_space_enabled: true,
                players,
            },
            card_set_for_game(players, true),
        )
        .expect("card-enabled game")
    }

    /// Mirror a played B035: the acquisition scan reads `played_cards` only.
    /// Seat 0 is forced active (tests/a010 precedent) so the seat-0 setup and
    /// assertions below hold at every player count regardless of the
    /// seed-drawn start player.
    fn b035_played_game(players: usize) -> Game {
        let mut game = b035_game(players);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("B035".to_owned());
        game
    }

    /// Seat 0 keeps `count` sheep in one four-cell pasture (capacity 8, enough
    /// for the one-sheep acquisitions used here).
    fn give_seat0_sheep(game: &mut Game, count: u32) {
        let player = &mut game.public.players[0];
        for &cell in &[5, 6, 7, 8] {
            player.farm[cell].tile = Tile::Pasture { id: 2 };
        }
        player.fences.extend(pasture_border(&[5, 6, 7, 8]));
        player.pastures.push(Pasture {
            id: 2,
            cells: vec![5, 6, 7, 8],
            animal: Some(Animal::Sheep),
            quantity: count,
        });
    }

    /// Acquire exactly one sheep through the AnimalMarket space, placed into
    /// pasture id 2.
    fn acquire_one_sheep_via_market(game: &mut Game) {
        game.apply(Action {
            space: Space::AnimalMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![(2, 1)],
                to_stables: vec![],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        })
        .expect("one sheep via the animal market");
    }

    #[test]
    fn b035_ordinary_sheep_market_score_and_once_ledger_survive_replay() {
        use crate::model::RoundCard;

        let cards = card_set_for_game(4, true);
        let mut hands = vec![vec!["B035".to_owned()], vec![], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "B035");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 4,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                (game.public.revealed.as_slice() == [RoundCard::SheepMarket]).then_some(game)
            })
            .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.available_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        let others = [
            Space::ClayPit,
            Space::Fishing,
            Space::ReedBank,
            Space::Copse,
            Space::Grove,
            Space::Hollow,
        ];
        let cells = vec![1, 2, 3];
        for round in 1..=5 {
            assert_eq!(game.public.round, round);
            let (space, detail) = if round == 4 {
                (
                    Space::Fencing,
                    Detail::Fence {
                        pastures: vec![cells.clone()],
                    },
                )
            } else {
                (Space::Forest, Detail::None)
            };
            work(&mut game, 0, space, detail);
            for (seat, space) in others[..3].iter().copied().enumerate() {
                work(&mut game, seat + 1, space, Detail::None);
            }
            if round == 1 {
                work(
                    &mut game,
                    0,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "B035".into(),
                    },
                );
            } else {
                work(&mut game, 0, Space::DayLaborer, Detail::None);
            }
            for (seat, space) in others[3..].iter().copied().enumerate() {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
        assert_eq!(game.public.round, 6);
        assert_eq!(game.public.animal_accumulations[&Space::SheepMarket], 6);
        let pasture = game.public.players[0]
            .pastures
            .iter()
            .find(|pasture| pasture.cells == cells)
            .unwrap()
            .id;
        assert_eq!(game.public.players[0].animal_acquisition_bonus_points, 0);
        assert!(game.public.players[0]
            .animal_acquisition_bonus_fired
            .is_empty());
        let before = Game::load_json(&game.save_json().unwrap()).unwrap();
        let mut wrong_early = before.clone();
        wrong_early.public.players[0]
            .animal_acquisition_bonus_fired
            .insert("B035".into());
        assert!(Game::load_json(&wrong_early.save_json().unwrap())
            .unwrap_err()
            .contains("animal acquisition bonus"));

        work(
            &mut game,
            0,
            Space::SheepMarket,
            Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![(pasture, 6)],
                to_stables: vec![],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        );
        let check = |game: &Game, sheep| {
            let p = &game.public.players[0];
            assert_eq!(p.animal_count(Animal::Sheep), sheep);
            assert_eq!(p.animal_acquisition_bonus_points, 2);
            assert_eq!(p.animal_acquisition_bonus_fired.len(), 1);
            assert!(p.animal_acquisition_bonus_fired.contains("B035"));
            assert_eq!(
                crate::score::score_with_cards(crate::score::ScoringInput::new(p, 0), &cards).categories["cards"],
                2
            );
        };
        check(&game, 6);
        for points_only in [false, true] {
            let mut altered = game.clone();
            if points_only {
                altered.public.players[0].animal_acquisition_bonus_points = 0;
            } else {
                altered.public.players[0]
                    .animal_acquisition_bonus_fired
                    .clear();
            }
            assert!(Game::load_json(&altered.save_json().unwrap())
                .unwrap_err()
                .contains("animal acquisition bonus"));
        }
        game = Game::load_json(&game.save_json().unwrap()).unwrap();
        check(&game, 6);
        for (seat, space) in others[..3].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        for (seat, space) in others[3..].iter().copied().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
        assert_eq!(game.public.round, 7);
        assert_eq!(game.public.animal_accumulations[&Space::SheepMarket], 1);
        work(
            &mut game,
            0,
            Space::SheepMarket,
            Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        );
        check(&game, 7);
        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            cards.clone(),
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, game.public);
        check(&replay, 7);
        check(&Game::load_json(&game.save_json().unwrap()).unwrap(), 7);
    }

    #[test]
    fn b035_pays_two_points_immediately_on_the_eighth_sheep_at_two_players() {
        let mut game = b035_played_game(2);
        give_seat0_sheep(&mut game, 7);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 7);
        assert_eq!(
            game.public.players[0].animal_acquisition_bonus_points, 0,
            "seven sheep are below the two-player threshold"
        );

        acquire_one_sheep_via_market(&mut game);

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 8);
        assert_eq!(
            game.public.players[0].animal_acquisition_bonus_points, 2,
            "B035: +2 bonus points as soon as the eighth sheep arrives"
        );
        assert!(game.public.players[0]
            .animal_acquisition_bonus_fired
            .contains("B035"));
    }

    #[test]
    fn b035_stays_silent_below_the_two_player_threshold() {
        let mut game = b035_played_game(2);
        give_seat0_sheep(&mut game, 6);

        acquire_one_sheep_via_market(&mut game);

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 7);
        assert_eq!(
            game.public.players[0].animal_acquisition_bonus_points, 0,
            "seven sheep still miss the eight-sheep threshold"
        );
        assert!(!game.public.players[0]
            .animal_acquisition_bonus_fired
            .contains("B035"));
    }

    #[test]
    fn b035_uses_the_six_sheep_threshold_at_four_players() {
        let mut game = b035_played_game(4);
        give_seat0_sheep(&mut game, 5);

        acquire_one_sheep_via_market(&mut game);

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 6);
        assert_eq!(
            game.public.players[0].animal_acquisition_bonus_points, 2,
            "B035: the fourth-player threshold is six sheep"
        );
        assert!(game.public.players[0]
            .animal_acquisition_bonus_fired
            .contains("B035"));
    }

    #[test]
    fn b035_pays_only_once_when_the_flock_drops_and_recovers() {
        let set = b035_projected(2);
        let mut player = Player::new(0, 0);
        player.played_cards.push("B035".to_owned());
        player.fences.extend(pasture_border(&[5, 6, 7, 8]));
        player.pastures.push(Pasture {
            id: 2,
            cells: vec![5, 6, 7, 8],
            animal: Some(Animal::Sheep),
            quantity: 8,
        });

        award_animal_acquisition_bonuses(&set, &mut player).expect("scan must not fail");
        assert_eq!(player.animal_acquisition_bonus_points, 2);
        assert!(player.animal_acquisition_bonus_fired.contains("B035"));

        // Count drops below the threshold: the award is not repeated.
        player
            .pastures
            .iter_mut()
            .find(|p| p.id == 2)
            .unwrap()
            .quantity = 7;
        award_animal_acquisition_bonuses(&set, &mut player).expect("scan must not fail");
        // ... and recovering to eight sheep again stays at the single award.
        player
            .pastures
            .iter_mut()
            .find(|p| p.id == 2)
            .unwrap()
            .quantity = 8;
        award_animal_acquisition_bonuses(&set, &mut player).expect("scan must not fail");

        assert_eq!(
            player.animal_acquisition_bonus_points, 2,
            "once per game: no second award after recovery"
        );
        assert_eq!(
            player.animal_acquisition_bonus_fired.len(),
            1,
            "B035 recorded as fired exactly once"
        );
    }

    #[test]
    fn b035_does_not_score_retroactively_for_sheep_kept_before_the_play() {
        // Same settled rule as A153/B154: the threshold is observed on an
        // acquisition after the card is in play, so a flock that already
        // exceeds it pays nothing when the card itself is played.
        let set = b035_projected(2);
        let mut player = Player::new(0, 0);
        player.fences.extend(pasture_border(&[5, 6, 7, 8]));
        player.pastures.push(Pasture {
            id: 2,
            cells: vec![5, 6, 7, 8],
            animal: Some(Animal::Sheep),
            quantity: 8,
        });
        award_animal_acquisition_bonuses(&set, &mut player).expect("scan must not fail");
        assert_eq!(
            player.animal_acquisition_bonus_points, 0,
            "B035 is not in play yet"
        );

        player.played_cards.push("B035".to_owned());
        award_animal_acquisition_bonuses(&set, &mut player).expect("scan must not fail");
        assert_eq!(player.animal_acquisition_bonus_points, 2);
    }
}
