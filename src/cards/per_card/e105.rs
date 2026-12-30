// E105 開拓者 (Pioneer) — Agricola Revised Edition 2016 occupation card.
//
// Printed rules summary (own words, Issue #3452 / data/bga-card-base-ledger.csv row E105):
// - Free occupation (0 food cost, 0 VP, eligible in 2/3/4-player games).
// - Effect 1 (On Play): when played, gain 1 building resource of your choice
//   (wood, clay, reed, or stone) and 1 food from the general supply.
// - Effect 2 (Before-Worker on most recently revealed action space): each time
//   you use the action space of the most recently revealed round card, before
//   taking that space's action, gain 1 building resource of your choice and
//   1 food from the general supply.

use crate::cards::{CardDefinition, CardEffect, CardKind, ChoiceGainOption, PostPlayDestination};
use crate::model::Good;

fn building_resource_options() -> Vec<ChoiceGainOption> {
    vec![
        ChoiceGainOption {
            good: Good::Wood,
            amount: 1,
            per_animal: None,
        },
        ChoiceGainOption {
            good: Good::Clay,
            amount: 1,
            per_animal: None,
        },
        ChoiceGainOption {
            good: Good::Reed,
            amount: 1,
            per_animal: None,
        },
        ChoiceGainOption {
            good: Good::Stone,
            amount: 1,
            per_animal: None,
        },
    ]
}

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E105".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayChoiceAndBonusGain {
                options: building_resource_options(),
                bonus_good: Good::Food,
                bonus_amount: 1,
            },
            CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard {
                options: building_resource_options(),
                bonus_good: Good::Food,
                bonus_amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play_in_context, card_set_for_game, default_registry,
        CardEffect, CardKind, CardPlayContext, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Improvement, RoundCard, Space, Tile};
    use crate::pending::{GainOption, PendingKind, PendingResolution, Transition};

    fn act(space: Space, detail: Detail) -> Action {
        Action { space, detail }
    }

    fn e105_hands(players: usize) -> Vec<Vec<String>> {
        let cards = card_set_for_game(players, true);
        let mut hands = vec![Vec::new(); players];
        hands[0].push("E105".to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "E105");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let cap = if seat == 0 && kind == CardKind::Occupation {
                    6
                } else {
                    7
                };
                hand.extend(deck.by_ref().take(cap).map(|card| card.id.clone()));
            }
        }
        hands
    }

    fn game_with_seed(players: usize, seed: u64) -> (Game, Vec<Vec<String>>) {
        let cards = card_set_for_game(players, true);
        let hands = e105_hands(players);
        let game = Game::with_cards_and_hands_with_start_player(
            Config {
                seed,
                additional_action_space_enabled: false,
                players,
            },
            cards,
            hands.clone(),
            0,
        )
        .expect("game setup with E105 must succeed");
        (game, hands)
    }

    /// True when `id` names a card of `cards` whose definition kind is
    /// `Occupation` (locates occupation slots in fixture hands).
    fn is_occupation(cards: &crate::cards::CardSet, id: &str) -> bool {
        cards.definition(id).is_some_and(|def| def.kind == CardKind::Occupation)
    }

    /// Same as [`game_with_seed`], but guarantees B109 is in player 0's hand:
    /// the fixture hand lists the first six occupations of the pool (canonical
    /// order starting at A085) and B109 sits far later, so the last occupation
    /// slot is swapped for B109 (`other_occ`, the first playable occupation,
    /// is unaffected). Hands are game setup recorded in the event log, so the
    /// replay verification can reconstruct the deal — unlike placing B109
    /// directly into the played area after the fact.
    fn game_with_seed_b109_in_p0_hand(players: usize, seed: u64) -> (Game, Vec<Vec<String>>) {
        let cards = card_set_for_game(players, true);
        assert!(
            cards.definition("B109").is_some(),
            "B109 must be in the {players}-player card pool"
        );
        let mut hands = e105_hands(players);
        if !hands[0].iter().any(|card| card == "B109") {
            let last_occupation = hands[0]
                .iter()
                .rposition(|card| card.as_str() != "E105" && is_occupation(&cards, card))
                .expect("the fixture hand must contain occupations");
            hands[0][last_occupation] = "B109".to_owned();
        }
        let game = Game::with_cards_and_hands_with_start_player(
            Config {
                seed,
                additional_action_space_enabled: false,
                players,
            },
            cards,
            hands.clone(),
            0,
        )
        .expect("game setup with E105 and B109 in hand must succeed");
        (game, hands)
    }

    /// Advances the current round using safe base/accumulating spaces
    /// (such as TravelingPlayers/Fishing/DayLaborer for food and Forest/ClayPit/
    /// ReedBank/Grove/Hollow for resources) until `game.public.round >= stop_round`,
    /// without triggering begging or reusing an occupied space.
    fn advance_rounds_feeding(game: &mut Game, stop_round: u8) {
        while game.public.round < stop_round {
            let ap = game.public.active_player;
            let used = &game.public.used;
            let available = game.available_spaces();
            let food_needed = game.public.players[ap].supply.get(Good::Food) < 3;
            let food_space = [Space::TravelingPlayers, Space::Fishing, Space::DayLaborer]
                .into_iter()
                .find(|&s| {
                    food_needed
                        && available.contains(&s)
                        && !used.contains(&s)
                        && (s == Space::DayLaborer
                            || game.public.accumulations.get(&s).copied().unwrap_or(0) >= 1)
                });
            let non_food_space = [
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::Grove,
                Space::Hollow,
                Space::Copse,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|&s| available.contains(&s) && !used.contains(&s))
            .or_else(|| {
                available.iter().copied().find(|&s| {
                    !used.contains(&s)
                        && !matches!(
                            s,
                            Space::Lessons
                                | Space::ExtraLessons
                                | Space::FarmExpansion
                                | Space::MeetingPlace
                                | Space::MajorImprovement
                                | Space::Fencing
                                | Space::GrainUtilization
                                | Space::SheepMarket
                                | Space::FamilyGrowthWithRoom
                                | Space::HouseRedevelopment
                                | Space::WesternQuarry
                                | Space::VegetableSeeds
                                | Space::PigMarket
                                | Space::CattleMarket
                                | Space::EasternQuarry
                                | Space::FamilyGrowthNoRoom
                                | Space::Cultivation
                                | Space::FarmRedevelopment
                        )
                })
            });
            let space = food_space
                .or(non_food_space)
                .expect("must find an available safe space while advancing rounds");
            game.apply(act(space, Detail::None))
                .expect("advancing round with simple base spaces must succeed");
        }
    }

    /// Finds a deterministic seed where `target` is revealed as early as
    /// possible (smallest `steps` from the back of `hidden_round_deck`) and
    /// advances cleanly through earlier rounds with E105 legally played on
    /// `Space::Lessons` in Round 1, stopping at the start of `target`'s round
    /// (`active_player == 0`, `used.is_empty()`, `revealed.last() == Some(target)`).
    fn e105_played_and_latest(players: usize, target: RoundCard) -> (Game, Vec<Vec<String>>) {
        let seed = (0..1024)
            .find(|&seed| {
                let (g, _) = game_with_seed(players, seed);
                g.hidden_round_deck.iter().rev().position(|&c| c == target)
                    == Some(target_earliest_offset(target) - 1)
            })
            .expect("deterministic seed must reveal target at its earliest round");
        let (mut game, hands) = game_with_seed(players, seed);
        let reveal_round =
            1 + u8::try_from(target_earliest_offset(target)).expect("round offset fits u8");

        // Round 1, turn 1: player 0 legally plays E105 on Lessons (0 fee -> +1 Wood, +1 Food).
        game.apply(act(
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E105".into(),
            },
        ))
        .expect("playing E105 on Lessons must succeed");

        // Complete Round 1 cleanly (feeding from TravelingPlayers/Forest so harvests never beg).
        advance_rounds_feeding(&mut game, reveal_round);
        assert_eq!(game.public.round, reveal_round);
        assert_eq!(game.public.revealed.last().copied(), Some(target));
        assert_eq!(game.public.active_player, 0);
        assert!(game.public.used.is_empty());
        (game, hands)
    }

    /// Earliest 0-based position from the back of `hidden_round_deck` for a
    /// round card (0 = Round 1, 1 = Round 2 for Stage 1, 4 = Round 5 for
    /// Stage 2, 7 = Round 8 for Stage 3).
    fn target_earliest_offset(target: RoundCard) -> usize {
        match target.stage() {
            1 => 1,
            2 => 4,
            3 => 7,
            4 => 9,
            5 => 11,
            6 => 13,
            _ => 1,
        }
    }

    /// Finds a deterministic seed where `target` is revealed in Round 2
    /// (`hidden_round_deck.iter().rev().nth(1) == Some(target)`).
    fn round2_seed_with_latest(players: usize, target: RoundCard) -> u64 {
        (0..512)
            .find(|&seed| {
                let (g, _) = game_with_seed(players, seed);
                g.hidden_round_deck.last().copied() == Some(target)
            })
            .expect("stage 1 round cards must appear in Round 2")
    }

    /// Inserts `card_id` into `player`'s played area for pre-existing
    /// board-state scenario tests while preserving the `CardState` location
    /// partition and `card_points` invariant under `Game::validate()`.
    fn place_card_in_play(game: &mut Game, player: usize, card_id: &str) {
        game.cards.undealt.retain(|c| c != card_id);
        for hand in &mut game.cards.hands {
            hand.retain(|c| c != card_id);
        }
        for disc in game.cards.discarded.values_mut() {
            disc.retain(|c| c != card_id);
        }
        if !game.public.players[player]
            .played_cards
            .iter()
            .any(|c| c == card_id)
        {
            game.public.players[player]
                .played_cards
                .push(card_id.to_owned());
            let pts = game
                .card_set
                .definition(card_id)
                .map_or(0, |def| def.points);
            game.public.players[player].card_points += pts;
        }
    }

    fn assert_save_load_and_replay(game: &Game, hands: &[Vec<String>]) {
        game.validate().expect("game must validate");
        let saved = game.save_json().expect("save_json must succeed");
        let loaded = Game::load_json(&saved).expect("load_json must succeed");
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.save_json().unwrap(), saved);

        let replayed = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            (*game.card_set).clone(),
            Some(hands.to_vec()),
            Some(0),
            &game.log.events,
        )
        .expect("replay_with_setup_and_start_player must succeed");
        assert_eq!(replayed.state_hash(), game.state_hash());
    }

    #[test]
    fn e105_definition_matches_ledger_spec_and_contract() {
        let def = card_definition();
        assert_eq!(def.id, "E105");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.effects.len(), 2);
        assert!(matches!(
            &def.effects[0],
            CardEffect::OnPlayChoiceAndBonusGain {
                options,
                bonus_good: Good::Food,
                bonus_amount: 1,
            } if options.len() == 4
                && options.iter().map(|o| o.good).collect::<Vec<_>>()
                    == [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                && options.iter().all(|o| o.amount == 1 && o.per_animal.is_none())
        ));
        assert!(matches!(
            &def.effects[1],
            CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard {
                options,
                bonus_good: Good::Food,
                bonus_amount: 1,
            } if options.len() == 4
                && options.iter().map(|o| o.good).collect::<Vec<_>>()
                    == [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                && options.iter().all(|o| o.amount == 1 && o.per_animal.is_none())
        ));
    }

    #[test]
    fn e105_is_collected_once_and_registered_in_default_and_game_pools() {
        let defs = all_per_card_definitions();
        assert_eq!(defs.iter().filter(|c| c.id == "E105").count(), 1);

        let registry = default_registry();
        let registered = registry
            .get_by_external("E105")
            .expect("E105 must be registered in default registry");
        assert_eq!(registered.external_id, "E105");
        assert_eq!(registered.kind, CardKind::Occupation);
        assert!(registered.cost.is_empty());
        assert_eq!(registered.points, 0);
        assert_eq!(registered.effects.len(), 2);
        assert_eq!(registered.post_play, PostPlayDestination::PlayedArea);

        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true)
                    .definition("E105")
                    .is_some(),
                "E105 must be in enabled {players}-player game pool"
            );
            assert!(
                card_set_for_game(players, false)
                    .definition("E105")
                    .is_none(),
                "E105 must not be in disabled-card game set"
            );
        }
    }

    #[test]
    fn e105_on_play_interactive_choice_all_four_building_resources() {
        for chosen_good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            let (mut game, hands) = game_with_seed(2, 11);
            let food_before = game.public.players[0].supply.get(Good::Food);
            assert_eq!(game.public.players[0].supply.get(chosen_good), 0);

            let tr = game
                .apply_with_decisions(act(
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "E105".into(),
                    },
                ))
                .expect("playing E105 interactively must pause on choice");
            let Transition::Paused(decision) = tr else {
                panic!("expected E105 on-play ChooseGain pause, got {tr:?}");
            };
            assert_eq!(decision.player, 0);
            let PendingKind::ChooseGain {
                ref source_card,
                ref options,
            } = decision.kind
            else {
                panic!("expected PendingKind::ChooseGain, got {:?}", decision.kind);
            };
            assert_eq!(source_card, "E105");
            assert_eq!(options.len(), 4);

            // Reject an unoffered good (Food) atomically without mutating state.
            let paused_json = game.save_json().unwrap();
            assert!(game
                .resolve_pending_and_resume(PendingResolution::ChooseGain {
                    chosen: GainOption {
                        good: Good::Food,
                        amount: 1,
                    },
                })
                .is_err());
            assert_eq!(game.save_json().unwrap(), paused_json);

            // Save & load while paused on E105 OnPlay decision, then resume.
            let mut loaded = Game::load_json(&paused_json).expect("load while paused must succeed");
            let done = loaded
                .resolve_pending_and_resume(PendingResolution::ChooseGain {
                    chosen: GainOption {
                        good: chosen_good,
                        amount: 1,
                    },
                })
                .expect("resolving E105 on-play choice must finish turn");
            assert!(matches!(done, Transition::Completed));
            assert!(loaded.public.players[0]
                .played_cards
                .iter()
                .any(|c| c == "E105"));
            assert!(loaded.public.used.contains(&Space::Lessons));
            assert_eq!(loaded.public.players[0].supply.get(chosen_good), 1);
            assert_eq!(
                loaded.public.players[0].supply.get(Good::Food),
                food_before + 1
            );
            assert!(loaded.pending.is_none());
            assert_save_load_and_replay(&loaded, &hands);
        }
    }

    #[test]
    fn e105_on_play_headless_apply_second_occupation_fee_and_extra_lessons() {
        // 1st occupation on Lessons (0 fee): gains default Wood(1) + Food(1).
        let (mut game, hands) = game_with_seed(2, 12);
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply(act(
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E105".into(),
            },
        ))
        .expect("headless apply playing E105 on Lessons must succeed");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 1
        );
        assert_save_load_and_replay(&game, &hands);

        // ExtraLessons (3-player, fee 2 food): fails closed when food is 0.
        let (mut game_fail, _) = game_with_seed(3, 14);
        game_fail.public.players[0].supply.set(Good::Food, 0);
        assert!(game_fail.available_spaces().contains(&Space::ExtraLessons));
        assert!(!game_fail.legal_spaces().contains(&Space::ExtraLessons));
        assert!(game_fail
            .apply(act(
                Space::ExtraLessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .is_err());
        assert_eq!(game_fail.public.players[0].supply.get(Good::Food), 0);
        assert_eq!(game_fail.public.players[0].supply.get(Good::Wood), 0);

        // 2nd occupation on Lessons (1 food fee paid before on-play gain):
        // R1: P0 plays another legal free occupation on Lessons, then fills food via
        // TravelingPlayers & Forest -> R2 with 2 food; pays 1 food fee, gains +1 wood & +1 food.
        let (mut game2, hands2) = game_with_seed(2, 13);
        let play_ctx = CardPlayContext::for_seat(&game2.card_set.definitions, &game2.public, 0);
        let other_occ = hands2[0]
            .iter()
            .find(|id| {
                id.as_str() != "E105"
                    && game2.card_set.definition(id).is_some_and(|c| {
                        c.kind == CardKind::Occupation
                            && can_play_in_context(
                                &game2.card_set,
                                c,
                                &game2.public.players[0],
                                play_ctx,
                                0,
                            )
                    })
            })
            .cloned()
            .expect("need another playable free occupation in hand");
        game2
            .apply(act(
                Space::Lessons,
                Detail::PlayOccupation { card_id: other_occ },
            ))
            .unwrap();
        advance_rounds_feeding(&mut game2, 2);
        assert_eq!(game2.public.round, 2);
        assert_eq!(game2.public.active_player, 0);
        let food_before = game2.public.players[0].supply.get(Good::Food);
        assert!(food_before >= 1);
        let wood_before = game2.public.players[0].supply.get(Good::Wood);
        game2
            .apply(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .expect("playing E105 as 2nd occupation on Lessons must succeed");
        // Paid 1 food fee, then gained +1 wood and +1 food -> net food unchanged, wood +1.
        assert_eq!(game2.public.players[0].supply.get(Good::Food), food_before);
        assert_eq!(
            game2.public.players[0].supply.get(Good::Wood),
            wood_before + 1
        );
        assert_save_load_and_replay(&game2, &hands2);

        // ExtraLessons (3-player, fee 2 food): earn 2 food legally across R1-R2,
        // then play E105 interactively.
        let (mut game3, hands3) = game_with_seed(3, 15);
        game3.apply(act(Space::Fishing, Detail::None)).unwrap();
        game3.apply(act(Space::Forest, Detail::None)).unwrap();
        game3.apply(act(Space::ClayPit, Detail::None)).unwrap();
        game3.apply(act(Space::ReedBank, Detail::None)).unwrap();
        game3.apply(act(Space::DayLaborer, Detail::None)).unwrap();
        game3.apply(act(Space::GrainSeeds, Detail::None)).unwrap();
        assert_eq!(game3.public.round, 2);
        assert_eq!(game3.public.active_player, 0);
        game3.apply(act(Space::Fishing, Detail::None)).unwrap();
        game3.apply(act(Space::Forest, Detail::None)).unwrap();
        game3.apply(act(Space::ClayPit, Detail::None)).unwrap();
        assert_eq!(game3.public.active_player, 0);
        assert!(game3.public.players[0].supply.get(Good::Food) >= 2);
        let food3_before = game3.public.players[0].supply.get(Good::Food);
        let tr = game3
            .apply_with_decisions(act(
                Space::ExtraLessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .expect("playing E105 on ExtraLessons must pause");
        assert!(matches!(tr, Transition::Paused(_)));
        let done = game3
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Clay,
                    amount: 1,
                },
            })
            .expect("resolving ExtraLessons E105 choice must finish turn");
        assert!(matches!(done, Transition::Completed));
        assert!(game3.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "E105"));
        assert_eq!(game3.public.players[0].supply.get(Good::Clay), 1);
        assert_eq!(
            game3.public.players[0].supply.get(Good::Food),
            food3_before - 1
        );
        assert_save_load_and_replay(&game3, &hands3);
    }

    #[test]
    fn e105_before_most_recent_round_card_grants_choice_and_food_before_action() {
        // Interactive path in Round 8 when VegetableSeeds is most recently revealed
        // (100% legal play through R1..R7 harvests: E105 legally played on Lessons in R1).
        let (mut game, hands) = e105_played_and_latest(2, RoundCard::VegetableSeeds);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        let reed_before = game.public.players[0].supply.get(Good::Reed);
        let food_before = game.public.players[0].supply.get(Good::Food);
        let veg_before = game.public.players[0].supply.vegetable;

        let tr = game
            .apply_with_decisions(act(Space::VegetableSeeds, Detail::None))
            .expect("using most recent round card with E105 must pause");
        let Transition::Paused(decision) = tr else {
            panic!("expected BeforeWork E105 ChooseGain pause, got {tr:?}");
        };
        assert!(matches!(
            &decision.kind,
            PendingKind::ChooseGain { source_card, options }
                if source_card == "E105" && options.len() == 4
        ));
        // Before resolution, action has NOT executed yet.
        assert!(!game.public.used.contains(&Space::VegetableSeeds));
        assert_eq!(game.public.players[0].supply.vegetable, veg_before);

        // Save & load while paused on E105 BeforeWork decision, then resume.
        let paused_saved = game.save_json().unwrap();
        let mut loaded = Game::load_json(&paused_saved).expect("load while paused must succeed");
        let done = loaded
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Reed,
                    amount: 1,
                },
            })
            .expect("resolving BeforeWork E105 choice must execute space");
        assert!(matches!(done, Transition::Completed));
        assert!(loaded.public.used.contains(&Space::VegetableSeeds));
        assert_eq!(
            loaded.public.players[0].supply.get(Good::Reed),
            reed_before + 1
        );
        assert_eq!(loaded.public.players[0].supply.get(Good::Wood), wood_before);
        assert_eq!(
            loaded.public.players[0].supply.get(Good::Food),
            food_before + 1
        );
        assert_eq!(loaded.public.players[0].supply.vegetable, veg_before + 1);
        assert_save_load_and_replay(&loaded, &hands);

        // Headless path in Round 5 when WesternQuarry is most recently revealed.
        let (mut wq_game, wq_hands) = e105_played_and_latest(2, RoundCard::WesternQuarry);
        let wq_wood_before = wq_game.public.players[0].supply.get(Good::Wood);
        let wq_food_before = wq_game.public.players[0].supply.get(Good::Food);
        let wq_stone_before = wq_game.public.players[0].supply.get(Good::Stone);
        wq_game
            .apply(act(Space::WesternQuarry, Detail::None))
            .expect("headless apply on most recent WesternQuarry with E105 must succeed");
        assert_eq!(
            wq_game.public.players[0].supply.get(Good::Wood),
            wq_wood_before + 1
        );
        assert_eq!(
            wq_game.public.players[0].supply.get(Good::Food),
            wq_food_before + 1
        );
        assert_eq!(
            wq_game.public.players[0].supply.get(Good::Stone),
            wq_stone_before + 1
        );
        assert_save_load_and_replay(&wq_game, &wq_hands);
    }

    #[test]
    fn e105_before_most_recent_round_card_pays_for_renovation_when_short_one_reed() {
        // Official ruling & BGA wiki (?p=2648) scenario:
        // 3 wood rooms, 3 clay, 0 reed -> E105 choosing Reed(1) + Food(1) pays for
        // Clay Renovation (3 clay + 1 reed) on the most recently revealed
        // HouseRedevelopment space.
        let (mut game, _) = e105_played_and_latest(2, RoundCard::HouseRedevelopment);
        {
            let p = &mut game.public.players[0];
            p.house = House::Wood;
            for cell in &mut p.farm {
                cell.tile = Tile::Empty;
            }
            p.farm[0].tile = Tile::Room;
            p.farm[1].tile = Tile::Room;
            p.farm[2].tile = Tile::Room;
            p.supply.set(Good::Wood, 0);
            p.supply.set(Good::Clay, 3);
            p.supply.set(Good::Reed, 0);
            p.supply.set(Good::Stone, 0);
            p.supply.set(Good::Food, 2);
        }
        let renovate = act(
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        );

        // Without E105 in play: HouseRedevelopment is NOT legal and fails closed.
        let mut without_e105 = game.clone();
        without_e105.public.players[0]
            .played_cards
            .retain(|c| c != "E105");
        without_e105.cards.undealt.push("E105".into());
        without_e105
            .validate()
            .expect("without-E105 state must validate");
        let without_hash = without_e105.state_hash();
        assert!(!without_e105
            .legal_spaces()
            .contains(&Space::HouseRedevelopment));
        assert!(without_e105.apply(renovate.clone()).is_err());
        assert_eq!(without_e105.state_hash(), without_hash);

        // With E105 in play: validate passes and HouseRedevelopment IS legal!
        game.validate().expect("renovation fixture must be valid");
        assert!(game.legal_spaces().contains(&Space::HouseRedevelopment));

        // Interactive path: choosing Wood fails atomically (state & pending intact!),
        // choosing Reed succeeds, completes Clay Renovation with +1 food net, and
        // replays identically via `apply_recorded`.
        let mut replayed = game.clone();
        let start_events = game.log.events.len();
        let tr = game
            .apply_with_decisions(renovate.clone())
            .expect("renovation with E105 must pause for building-resource choice");
        assert!(matches!(tr, Transition::Paused(_)));
        let paused_hash = game.state_hash();
        assert!(game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Wood,
                    amount: 1,
                },
            })
            .is_err());
        assert_eq!(game.state_hash(), paused_hash);
        assert!(game.pending().is_some());

        let done = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Reed,
                    amount: 1,
                },
            })
            .expect("choosing Reed(1) must pay for Clay Renovation");
        assert!(matches!(done, Transition::Completed));
        assert_eq!(game.public.players[0].house, House::Clay);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 3);
        game.validate()
            .expect("post-renovation state must validate");
        let replay_events = &game.log.events[start_events..];
        for i in 0..replay_events.len() {
            replayed
                .apply_recorded_at(replay_events, i, false)
                .expect("replaying interactive E105 renovation events must succeed");
        }
        assert_eq!(replayed.state_hash(), game.state_hash());

        // Headless path: one-shot `apply` auto-selects the viable building resource (Reed)
        // and replays identically via `apply_recorded`.
        let mut headless_game = without_e105;
        place_card_in_play(&mut headless_game, 0, "E105");
        headless_game
            .validate()
            .expect("headless fixture must validate");
        let mut headless_replayed = headless_game.clone();
        let start_len = headless_game.log.events.len();
        headless_game
            .apply(renovate)
            .expect("headless Renovation with E105 short 1 reed must succeed");
        assert_eq!(headless_game.public.players[0].house, House::Clay);
        assert_eq!(headless_game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(headless_game.public.players[0].supply.get(Good::Reed), 0);
        assert_eq!(headless_game.public.players[0].supply.get(Good::Food), 3);
        headless_game
            .validate()
            .expect("headless post-renovation state must validate");
        for event in &headless_game.log.events[start_len..] {
            headless_replayed
                .apply_recorded(event)
                .expect("replaying headless E105 renovation event must succeed");
        }
        assert_eq!(headless_replayed.state_hash(), headless_game.state_hash());
    }

    #[test]
    fn e105_before_most_recent_round_card_pays_for_fencing_and_major_improvement() {
        // 1) 100% legal end-to-end Fencing test in Round 2 (no injected resources):
        // R1 (2p): P0 takes Forest (3 wood), P1 takes ClayPit, P0 plays E105 on Lessons
        // choosing Clay(1) (+1 clay, +1 food, stays 3 wood), P1 takes ReedBank -> R2 Fencing.
        let fence_seed = round2_seed_with_latest(2, RoundCard::Fencing);
        let (mut fence_game, fence_hands) = game_with_seed(2, fence_seed);
        fence_game.apply(act(Space::Forest, Detail::None)).unwrap();
        assert_eq!(fence_game.public.players[0].supply.get(Good::Wood), 3);
        fence_game.apply(act(Space::ClayPit, Detail::None)).unwrap();
        let tr_play = fence_game
            .apply_with_decisions(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .unwrap();
        assert!(matches!(tr_play, Transition::Paused(_)));
        fence_game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Clay,
                    amount: 1,
                },
            })
            .unwrap();
        assert_eq!(fence_game.public.players[0].supply.get(Good::Wood), 3);
        let fence_food_before = fence_game.public.players[0].supply.get(Good::Food);
        fence_game
            .apply(act(Space::ReedBank, Detail::None))
            .unwrap();
        assert_eq!(fence_game.public.round, 2);
        assert_eq!(
            fence_game.public.revealed.last().copied(),
            Some(RoundCard::Fencing)
        );
        assert_eq!(fence_game.public.active_player, 0);

        let fence_act = act(
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![2]],
            },
        );
        assert!(fence_game.legal_spaces().contains(&Space::Fencing));
        let tr_fence = fence_game
            .apply_with_decisions(fence_act.clone())
            .expect("Fencing with 3 wood + E105 must pause");
        assert!(matches!(tr_fence, Transition::Paused(_)));
        // Choosing Clay(1) leaves only 3 wood (< 4 wood for 1-cell pasture) -> fails atomically!
        let paused_hash = fence_game.state_hash();
        assert!(fence_game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Clay,
                    amount: 1,
                },
            })
            .is_err());
        assert_eq!(fence_game.state_hash(), paused_hash);
        // Choosing Wood(1) gives 4 wood -> builds 1-cell pasture, spends 4 wood, +1 food!
        let done = fence_game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Wood,
                    amount: 1,
                },
            })
            .expect("choosing Wood(1) must pay for 1-cell pasture");
        assert!(matches!(done, Transition::Completed));
        assert_eq!(fence_game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(
            fence_game.public.players[0].supply.get(Good::Food),
            fence_food_before + 1
        );
        assert_eq!(fence_game.public.players[0].pastures.len(), 1);
        assert_save_load_and_replay(&fence_game, &fence_hands);

        // 2) 100% legal end-to-end MajorImprovement (Fireplace2, costs 2 clay) in Round 2:
        // R1 (2p): P0 takes ClayPit (1 clay), P1 takes Forest, P0 plays E105 on Lessons
        // choosing Reed(1) (+1 reed, +1 food, stays 1 clay), P1 takes ReedBank -> R2.
        let imp_seed = round2_seed_with_latest(2, RoundCard::MajorImprovement);
        let (mut imp_game, imp_hands) = game_with_seed(2, imp_seed);
        imp_game.apply(act(Space::ClayPit, Detail::None)).unwrap();
        imp_game.apply(act(Space::Forest, Detail::None)).unwrap();
        imp_game
            .apply(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .unwrap();
        assert_eq!(imp_game.public.players[0].supply.get(Good::Clay), 1);
        imp_game.apply(act(Space::ReedBank, Detail::None)).unwrap();
        assert_eq!(imp_game.public.round, 2);
        assert_eq!(
            imp_game.public.revealed.last().copied(),
            Some(RoundCard::MajorImprovement)
        );
        assert_eq!(imp_game.public.active_player, 0);
        let imp_food_before = imp_game.public.players[0].supply.get(Good::Food);

        let buy_fireplace = act(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        );
        assert!(imp_game.legal_spaces().contains(&Space::MajorImprovement));
        let tr_imp = imp_game
            .apply_with_decisions(buy_fireplace.clone())
            .expect("MajorImprovement with 1 clay + E105 must pause");
        assert!(matches!(tr_imp, Transition::Paused(_)));
        let imp_paused_hash = imp_game.state_hash();
        assert!(imp_game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Wood,
                    amount: 1,
                },
            })
            .is_err());
        assert_eq!(imp_game.state_hash(), imp_paused_hash);
        let done = imp_game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Clay,
                    amount: 1,
                },
            })
            .expect("choosing Clay(1) must pay for Fireplace2");
        assert!(matches!(done, Transition::Completed));
        assert!(imp_game.public.players[0]
            .improvements
            .contains(&Improvement::Fireplace2));
        assert_eq!(imp_game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(
            imp_game.public.players[0].supply.get(Good::Food),
            imp_food_before + 1
        );
        assert_save_load_and_replay(&imp_game, &imp_hands);

        // Headless MajorImprovement auto-selects Clay(1) and succeeds in one shot.
        let (mut imp_headless, imp_headless_hands) = game_with_seed(2, imp_seed);
        imp_headless
            .apply(act(Space::ClayPit, Detail::None))
            .unwrap();
        imp_headless
            .apply(act(Space::Forest, Detail::None))
            .unwrap();
        imp_headless
            .apply(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .unwrap();
        imp_headless
            .apply(act(Space::ReedBank, Detail::None))
            .unwrap();
        imp_headless
            .apply(buy_fireplace)
            .expect("headless MajorImprovement Fireplace2 with 1 clay + E105 must succeed");
        assert!(imp_headless.public.players[0]
            .improvements
            .contains(&Improvement::Fireplace2));
        assert_eq!(imp_headless.public.players[0].supply.get(Good::Clay), 0);
        assert_save_load_and_replay(&imp_headless, &imp_headless_hands);
    }

    #[test]
    fn e105_does_not_trigger_on_base_spaces_older_round_cards_or_other_players() {
        // Round 8 where WesternQuarry was revealed earlier (Round 5) and
        // VegetableSeeds is the most recently revealed round card (Round 8).
        let seed = (0..1024)
            .find(|&seed| {
                let g = Game::new(Config {
                    seed,
                    additional_action_space_enabled: false,
                    players: 2,
                });
                let rev = &g.hidden_round_deck;
                rev.iter()
                    .rev()
                    .position(|&c| c == RoundCard::VegetableSeeds)
                    == Some(6)
                    && rev
                        .iter()
                        .rev()
                        .position(|&c| c == RoundCard::WesternQuarry)
                        == Some(3)
            })
            .expect("seed must reveal WesternQuarry in R5 and VegetableSeeds in R8");

        let setup_r8 = || {
            let (mut g, hands) = game_with_seed(2, seed);
            g.apply(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .unwrap();
            advance_rounds_feeding(&mut g, 8);
            assert_eq!(g.public.round, 8);
            assert_eq!(
                g.public.revealed.last().copied(),
                Some(RoundCard::VegetableSeeds)
            );
            assert!(g.public.revealed.contains(&RoundCard::WesternQuarry));
            assert_eq!(g.public.active_player, 0);
            (g, hands)
        };

        // 1) Using an older revealed round card (WesternQuarry) does NOT trigger E105.
        let (mut older_game, _) = setup_r8();
        assert!(older_game.public.revealed.len() >= 2);
        let food0 = older_game.public.players[0].supply.get(Good::Food);
        let wood0 = older_game.public.players[0].supply.get(Good::Wood);
        let stone0 = older_game.public.players[0].supply.get(Good::Stone);
        older_game
            .apply(act(Space::WesternQuarry, Detail::None))
            .unwrap();
        assert_eq!(older_game.public.players[0].supply.get(Good::Food), food0);
        assert_eq!(older_game.public.players[0].supply.get(Good::Wood), wood0);
        assert!(older_game.public.players[0].supply.get(Good::Stone) > stone0);

        // 2) Using a base space (Forest) does NOT trigger E105.
        let (mut base_game, _) = setup_r8();
        let food_base = base_game.public.players[0].supply.get(Good::Food);
        let wood_base = base_game.public.players[0].supply.get(Good::Wood);
        base_game.apply(act(Space::Forest, Detail::None)).unwrap();
        assert_eq!(
            base_game.public.players[0].supply.get(Good::Food),
            food_base
        );
        assert_eq!(
            base_game.public.players[0].supply.get(Good::Wood),
            wood_base + 3
        );

        // 3) Another player (player 1) using the most recently revealed round card
        //    (VegetableSeeds) does NOT trigger player 0's E105 (nor grant anything to player 1).
        let (mut other_game, _) = setup_r8();
        other_game
            .apply(act(Space::DayLaborer, Detail::None))
            .unwrap();
        assert_eq!(other_game.public.active_player, 1);
        let p0_food = other_game.public.players[0].supply.get(Good::Food);
        let p0_wood = other_game.public.players[0].supply.get(Good::Wood);
        let p0_veg = other_game.public.players[0].supply.vegetable;
        let p1_food = other_game.public.players[1].supply.get(Good::Food);
        let p1_wood = other_game.public.players[1].supply.get(Good::Wood);
        let p1_veg = other_game.public.players[1].supply.vegetable;
        other_game
            .apply(act(Space::VegetableSeeds, Detail::None))
            .unwrap();
        assert_eq!(other_game.public.players[0].supply.get(Good::Food), p0_food);
        assert_eq!(other_game.public.players[0].supply.get(Good::Wood), p0_wood);
        assert_eq!(other_game.public.players[0].supply.vegetable, p0_veg);
        assert_eq!(other_game.public.players[1].supply.get(Good::Food), p1_food);
        assert_eq!(other_game.public.players[1].supply.get(Good::Wood), p1_wood);
        assert_eq!(other_game.public.players[1].supply.vegetable, p1_veg + 1);
    }

    #[test]
    fn e105_on_play_with_b109_in_play_resolves_both_decisions_in_order() {
        // B109 製紙業者 (Paper Maker): playing a 2nd occupation while holding 1 wood
        // opens a B109 food offer. Playing E105 as that 2nd occupation must grant
        // E105's +1 food once and queue E105's ChooseGain so neither decision is lost.
        let (mut game, hands) = game_with_seed(2, 21);
        let play_ctx = CardPlayContext::for_seat(&game.card_set.definitions, &game.public, 0);
        let other_occ = hands[0]
            .iter()
            .find(|id| {
                id.as_str() != "E105"
                    && game.card_set.definition(id).is_some_and(|c| {
                        c.kind == CardKind::Occupation
                            && can_play_in_context(
                                &game.card_set,
                                c,
                                &game.public.players[0],
                                play_ctx,
                                0,
                            )
                    })
            })
            .cloned()
            .expect("need another playable free occupation");
        // R1: P0 plays other_occ on Lessons, then earns food legally -> R2 with active_player == 0.
        game.apply(act(
            Space::Lessons,
            Detail::PlayOccupation { card_id: other_occ },
        ))
        .unwrap();
        advance_rounds_feeding(&mut game, 2);
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);

        // Put B109 in player 0's played area and 1 wood in supply (validates cleanly).
        place_card_in_play(&mut game, 0, "B109");
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Food, 2);
        game.validate().expect("B109 fixture must validate");

        let tr = game
            .apply_with_decisions(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .expect("playing E105 with B109 must pause");
        let Transition::Paused(b109_pending) = tr else {
            panic!("expected B109 pause first, got {tr:?}");
        };
        assert!(b109_pending.is_b109_occupation_offer());
        // Lessons 2nd-occupation fee (1 food) was paid, E105's fixed +1 food landed once.
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);

        // Resolve B109 by declining it -> must transition into E105's ChooseGain pause.
        let next_tr = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": false}),
            })
            .expect("resolving B109 must open queued E105 ChooseGain");
        let Transition::Paused(e105_pending) = next_tr else {
            panic!("expected queued E105 ChooseGain pause, got {next_tr:?}");
        };
        assert!(matches!(
            &e105_pending.kind,
            PendingKind::ChooseGain { source_card, .. } if source_card == "E105"
        ));
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);

        let done = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Stone,
                    amount: 1,
                },
            })
            .expect("resolving E105 ChooseGain must complete Lessons");
        assert!(matches!(done, Transition::Completed));
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "E105"));
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
        game.validate().expect("post B109+E105 state must validate");
    }

    #[test]
    fn e105_on_play_with_b109_in_play_confirmed_resolves_both_decisions_in_order() {
        // PR #3688 P1 regression (confirmed composite path): confirming the
        // B109 offer (pay 1 wood, gain 1 food per occupation already in play:
        // the round-1 occupation AND B109 itself, which is also an occupation
        // — see b109_paper_maker_offers_wood_for_food_per_existing_occupation
        // and the ledger row B109 「自分の前にある職業カード1枚につき」) must
        // hand the typed queue to the PostWork resume, which opens E105's
        // ChooseGain for its recorded owner; the Lessons work step then
        // completes exactly once and the whole flow replays.
        //
        // This test keeps the save/load/replay verification, so B109 enters
        // play as a real recorded action instead of a fixture edit: a direct
        // `place_card_in_play`/supply overwrite leaves every later event's
        // prestate hash unreconstructible from the log, and `Game::load_json`
        // rejects the save with "replay prestate hash mismatch". B109 is
        // therefore dealt to player 0's hand by the setup fixture and played
        // as the 2nd occupation on Lessons in Round 2; E105 follows as the
        // 3rd occupation in Round 3 (the Lessons fee stays a flat 1 food),
        // reproducing the decline sibling's B109 trigger state: B109 in
        // play, 2 occupations counted, 1 wood affordable.
        let (mut game, hands) = game_with_seed_b109_in_p0_hand(2, 21);
        let play_ctx = CardPlayContext::for_seat(&game.card_set.definitions, &game.public, 0);
        let other_occ = hands[0]
            .iter()
            .find(|id| {
                id.as_str() != "E105"
                    && game.card_set.definition(id).is_some_and(|c| {
                        c.kind == CardKind::Occupation
                            && can_play_in_context(
                                &game.card_set,
                                c,
                                &game.public.players[0],
                                play_ctx,
                                0,
                            )
                    })
            })
            .cloned()
            .expect("need another playable free occupation");
        // R1: P0 plays other_occ on Lessons (1st occupation, 0 fee); the
        // round completes with safe base spaces (P1 Forest/ClayPit, P0 a food
        // space), leaving P0 at least the 2 food the two fees need.
        game.apply(act(
            Space::Lessons,
            Detail::PlayOccupation { card_id: other_occ },
        ))
        .unwrap();
        advance_rounds_feeding(&mut game, 2);
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        let food_r2 = game.public.players[0].supply.get(Good::Food);
        assert!(food_r2 >= 2, "Round 2 must afford both Lessons fees");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);

        // R2 action 1: P0 plays B109 as the 2nd occupation (1 food fee). The
        // offer scan skips the card being played, so no B109 pause here.
        game.apply(act(
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B109".into(),
            },
        ))
        .expect("playing B109 as the 2nd occupation must succeed");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "B109"));
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_r2 - 1);

        // P1 takes two non-wood spaces (ClayPit, ReedBank); P0's 2nd R2
        // action takes Forest so the B109 offer (pay 1 wood) is affordable
        // in Round 3. Hand turns alternate, so Forest must come before
        // ReedBank: after P1's ClayPit it is P0's turn.
        game.apply(act(Space::ClayPit, Detail::None)).unwrap();
        let wood_before_forest = game.public.players[0].supply.get(Good::Wood);
        game.apply(act(Space::Forest, Detail::None)).unwrap();
        game.apply(act(Space::ReedBank, Detail::None)).unwrap();
        let wood_r3 = game.public.players[0].supply.get(Good::Wood);
        assert_eq!(wood_r3, wood_before_forest + 3);
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.active_player, 0);

        // R3 action 1: P0 plays E105 on Lessons (3rd occupation, 1 food fee).
        // B109 is in play and the wood offer is affordable, so the B109 offer
        // pauses first with E105's ChooseGain queued behind it.
        let stone_r3 = game.public.players[0].supply.get(Good::Stone);
        let tr = game
            .apply_with_decisions(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .expect("playing E105 with B109 must pause");
        let Transition::Paused(b109_pending) = tr else {
            panic!("expected B109 pause first, got {tr:?}");
        };
        assert!(b109_pending.is_b109_occupation_offer());
        // The R2 B109 fee and the R3 Lessons fee were each paid and E105's
        // fixed +1 food landed once: one less food than Round 2 started with.
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_r2 - 1);
        let food_at_pause = game.public.players[0].supply.get(Good::Food);
        // The queued choice behind B109 carries owner + firing receipt.
        let queued = crate::pending::queued_on_play_choices(&b109_pending.context)
            .expect("queued on-play choices must parse");
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].owner, 0);
        assert_eq!(queued[0].source_card, "E105");
        assert_eq!(queued[0].options.len(), 4);

        // Confirm B109: pays the wood, gains 2 food (the 2 occupations
        // already in play: other_occ AND B109 itself), then opens E105.
        let next_tr = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true}),
            })
            .expect("confirming B109 must open queued E105 ChooseGain");
        let Transition::Paused(e105_pending) = next_tr else {
            panic!("expected queued E105 ChooseGain pause, got {next_tr:?}");
        };
        assert!(matches!(
            &e105_pending.kind,
            PendingKind::ChooseGain { source_card, .. } if source_card == "E105"
        ));
        assert_eq!(e105_pending.player, 0);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), wood_r3 - 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_at_pause + 2
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Stone,
                    amount: 1,
                },
            })
            .expect("resolving E105 ChooseGain must complete Lessons");
        assert!(matches!(done, Transition::Completed));
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "E105"));
        assert!(game.public.used.contains(&Space::Lessons));
        assert_eq!(game.public.players[0].supply.get(Good::Wood), wood_r3 - 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), stone_r3 + 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_at_pause + 2
        );
        game.validate().expect("post B109+E105 state must validate");
        assert_save_load_and_replay(&game, &hands);
    }

    #[test]
    fn e105_queued_behind_e167_dairy_chain_transfers_through_child() {
        // PR #3688 P1 regression (nested-child transfer path): the queued
        // E105 choice sits behind the first dairy decision; resolving it
        // stamps the next player's dairy decision, and the queue must
        // transfer onto that child (keeping the child's continuation) and
        // finally open for its recorded owner (player 0) after the last
        // dairy answer — with the work step completing exactly once.
        fn filler_def(id: String, kind: CardKind, cost: Vec<(Good, u32)>) -> crate::cards::CardDefinition {
            crate::cards::CardDefinition {
                use_limit: None,
                id,
                kind,
                cost,
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            }
        }
        let mut definitions = vec![
            card_definition(),
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == "E167")
                .expect("E167 must be defined in the per-card pool"),
        ];
        definitions.extend((0..14).flat_map(|index| {
            [
                filler_def(
                    format!("E105_TEST_FILLER_OCC_{index}"),
                    CardKind::Occupation,
                    vec![],
                ),
                filler_def(
                    format!("E105_TEST_FILLER_MIN_{index}"),
                    CardKind::MinorImprovement,
                    vec![(Good::Wood, 1)],
                ),
            ]
        }));
        let set = crate::cards::CardSet { definitions };
        set.validate(2).expect("the E105/E167 test set must be valid");
        let hands: Vec<Vec<String>> = (0..2)
            .map(|seat| {
                let mut hand = Vec::new();
                if seat == 0 {
                    hand.push("E167".to_owned());
                }
                let occ_start = seat * 7 + usize::from(seat == 0);
                hand.extend(
                    (occ_start..occ_start + 7 - usize::from(seat == 0))
                        .map(|i| format!("E105_TEST_FILLER_OCC_{i}")),
                );
                hand.extend(
                    (seat * 7..seat * 7 + 7).map(|i| format!("E105_TEST_FILLER_MIN_{i}")),
                );
                hand
            })
            .collect();
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 11,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("the E105/E167 test game must set up");
        game.public.players[0].supply.set(Good::Food, 3);
        // E105 already in player 0's played area at index 0 (its on-play
        // choice is queued behind the dairy chain by the fixture below).
        place_card_in_play(&mut game, 0, "E105");

        let tr = game
            .apply_with_decisions(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E167".into(),
                },
            ))
            .expect("playing E167 must pause on the dairy chain");
        let Transition::Paused(dairy0) = tr else {
            panic!("expected first dairy pause, got {tr:?}");
        };
        assert!(dairy0.is_e167_dairy_offer());
        assert_eq!(dairy0.player, 0);
        // Lessons 2nd-occupation fee (E105 already in play) was paid.
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);

        // Stamp next: the typed queue entry the E105 on-play dispatch
        // would have appended behind this dairy decision.
        let options: Vec<GainOption> = super::building_resource_options()
            .iter()
            .filter(|opt| opt.per_animal.is_none())
            .map(|opt| GainOption {
                good: opt.good,
                amount: opt.amount,
            })
            .collect();
        crate::pending::push_queued_on_play_choice(
            &mut game.pending.as_mut().expect("dairy pending").context,
            crate::pending::QueuedOnPlayChoice {
                owner: 0,
                source_card: "E105".to_owned(),
                options,
                card_index: 0,
                effect_index: 0,
            },
        )
        .expect("queue entry must stamp");

        // Player 0 picks food: the next dairy decision (player 1) opens
        // and must carry the transferred queue.
        let next_tr = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"good": Good::Food, "amount": 2}),
            })
            .expect("resolving dairy for player 0 must open player 1");
        let Transition::Paused(dairy1) = next_tr else {
            panic!("expected second dairy pause, got {next_tr:?}");
        };
        assert!(dairy1.is_e167_dairy_offer());
        assert_eq!(dairy1.player, 1);
        assert!(
            dairy1
                .context
                .get(crate::pending::QUEUED_ON_PLAY_CHOICES_KEY)
                .is_some(),
            "queue must transfer onto the nested dairy child"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Food), 4);

        // Player 1 picks food: dairy chain ends (owner cattle granted by
        // the handler) and the queued E105 choice opens for player 0.
        // Unlike the E167 scenario fixtures, this test never zeroes
        // supplies, so seat 1 still holds the engine's initial 3 food
        // (docs/design.md: start player 2, other players 3). The dairy
        // choice must add exactly +2 on top of that base.
        let food_p1_before_dairy = game.public.players[1].supply.get(Good::Food);
        assert_eq!(food_p1_before_dairy, 3);
        let next_tr = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"good": Good::Food, "amount": 2}),
            })
            .expect("resolving dairy for player 1 must open queued E105");
        let Transition::Paused(e105_pending) = next_tr else {
            panic!("expected queued E105 ChooseGain pause, got {next_tr:?}");
        };
        assert!(matches!(
            &e105_pending.kind,
            PendingKind::ChooseGain { source_card, .. } if source_card == "E105"
        ));
        assert_eq!(e105_pending.player, 0);
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            food_p1_before_dairy + 2
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Stone,
                    amount: 1,
                },
            })
            .expect("resolving E105 ChooseGain must complete Lessons");
        assert!(matches!(done, Transition::Completed));
        assert!(game.public.used.contains(&Space::Lessons));
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 4);
        // The final E105 ChooseGain (Stone) must leave player 1's dairy
        // gain untouched.
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            food_p1_before_dairy + 2
        );
        game.validate().expect("post dairy+E105 state must validate");
    }

    #[test]
    fn e105_three_and_four_player_games_play_trigger_and_replay() {
        for (players, seed) in [(3usize, 33u64), (4usize, 34u64)] {
            // 1) On-play on Lessons in 3p and 4p games.
            let (mut game, hands) = game_with_seed(players, seed);
            let food_before = game.public.players[0].supply.get(Good::Food);
            game.apply(act(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E105".into(),
                },
            ))
            .expect("E105 must be playable in 3- and 4-player games");
            assert!(game.public.players[0]
                .played_cards
                .iter()
                .any(|c| c == "E105"));
            assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
            assert_eq!(
                game.public.players[0].supply.get(Good::Food),
                food_before + 1
            );
            assert_save_load_and_replay(&game, &hands);

            // 2) Before-worker on most recently revealed action space in 3p and 4p games.
            let (mut r5_game, r5_hands) = e105_played_and_latest(players, RoundCard::WesternQuarry);
            let wood_before = r5_game.public.players[0].supply.get(Good::Wood);
            let food_before = r5_game.public.players[0].supply.get(Good::Food);
            let stone_before = r5_game.public.players[0].supply.get(Good::Stone);
            let tr = r5_game
                .apply_with_decisions(act(Space::WesternQuarry, Detail::None))
                .expect("using most recent round card in 3p/4p must pause");
            assert!(matches!(tr, Transition::Paused(_)));
            let done = r5_game
                .resolve_pending_and_resume(PendingResolution::ChooseGain {
                    chosen: GainOption {
                        good: Good::Wood,
                        amount: 1,
                    },
                })
                .expect("resolving BeforeWork E105 choice in 3p/4p must succeed");
            assert!(matches!(done, Transition::Completed));
            assert!(r5_game.public.used.contains(&Space::WesternQuarry));
            assert_eq!(
                r5_game.public.players[0].supply.get(Good::Wood),
                wood_before + 1
            );
            assert_eq!(
                r5_game.public.players[0].supply.get(Good::Food),
                food_before + 1
            );
            assert_eq!(
                r5_game.public.players[0].supply.get(Good::Stone),
                stone_before + 1
            );
            assert_save_load_and_replay(&r5_game, &r5_hands);
        }
    }
}
