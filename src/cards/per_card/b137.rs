// B137 卸売業者 (Wholesaler) - per-card definition (Issue #3373).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// See data/bga-card-base-ledger.csv row B137 for the printed wording.
//
// Identity (ledger row; data/bga-card-specs/B137.json): occupation, no printed
// cost, no prerequisite, 0 printed points, played area. The ledger records
// 2016 Consul Dirigens eligibility 2 = no / 3-4 = yes, so the definition
// starts with `CardRequirement::MinimumPlayers(3)` exactly like A130/A144 and
// other 3-4-player occupations.
//
// Ruling sources (own words; no rulebook PDF or card image is reproduced):
// - Official: the 2016 Lookout revised rules (recorded in the repository's
//   spec references and docs/rule-decisions.md) require a gained animal to be
//   accommodated on the farm, cooked with an eligible improvement, or
//   returned to the general supply. The boar and cattle tokens therefore use
//   the engine's normal animal-placement decision, not a bespoke rule.
// - Unofficial / secondary: the Agricola Revised Edition Unofficial
//   Compendium v4.1 entry and the third-party BGA card wiki page
//   https://agricola.cloudfree.jp/?p=3120 agree that the four items map to the
//   four action-space cards revealed on round spaces 8-11 and may be taken
//   once each, in any later round (e.g. round 14). BGA bug #72146
//   (https://br.boardgamearena.com/bug?id=72146) reports the same "usable in
//   any round once revealed" reading.
//
// Which four spaces are they? The board's round cards are fixed by stage
// (`crate::model::RoundCard::stage`): Vegetable Seeds and Pig Market are
// stage 3 (round spaces 8-9), Cattle Market and Eastern Quarry are stage 4
// (round spaces 10-11). Those are exactly the action-space cards of round
// spaces 8-11, so the stone token belongs to EASTERN Quarry (the stage-2
// Western Quarry sits on round spaces 5-7). docs/rule-decisions.md records an
// older 2026-12-04 note naming the Western Quarry; that note conflicts with
// the stage layout and with the four-space reading in same file's 2026-12-13
// entry, and the stage layout is the engine-verifiable source, so the
// Eastern-Quarry mapping is implemented here. This is called out in the PR
// body as an unofficial-source discrepancy.
//
// Mechanism:
// - On play `CardEffect::CardStackLoadMultiset` loads the four tokens into
//   `PublicState::card_stacks` (the C081/D156 multiset carrier) through
//   `Game::load_played_card_stacks`; nothing enters the personal supply.
// - Each token has an `AfterWorkerTakeCardStackToken { space, token }` effect
//   handled by `card_events::resolve::after_worker`. The handler requires the
//   space's revealed slot to be 8..=11 (so a copied future space grants
//   nothing before its reveal), removes the token, credits a good straight to
//   the supply, and pauses on the usual `ChooseAnimalPlacement` decision for
//   an animal. A missing token is a no-op, so a second use of the same space
//   grants nothing.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`; the per-card chain keeps it in the default
// registry and the `MinimumPlayers(3)` prerequisite keeps it out of the
// 2-player pool.
//
// Spec: data/bga-card-specs/B137.json; contract: data/bga-card-tests/B137.json.

use crate::card_stack::CardStackToken;
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Animal, Good, Space};

/// The card id, shared by the definition and the tests.
pub const CARD_ID: &str = "B137";

/// The four tokens placed on the card at play (an unordered multiset).
pub fn initial_tokens() -> Vec<CardStackToken> {
    vec![
        CardStackToken::Good(Good::Vegetable),
        CardStackToken::Animal(Animal::Boar),
        CardStackToken::Good(Good::Stone),
        CardStackToken::Animal(Animal::Cattle),
    ]
}

/// Returns the CardDefinition for B137 卸売業者 (Wholesaler).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::CardStackLoadMultiset {
                tokens: initial_tokens(),
            },
            CardEffect::AfterWorkerTakeCardStackToken {
                space: Space::VegetableSeeds,
                token: CardStackToken::Good(Good::Vegetable),
            },
            CardEffect::AfterWorkerTakeCardStackToken {
                space: Space::PigMarket,
                token: CardStackToken::Animal(Animal::Boar),
            },
            CardEffect::AfterWorkerTakeCardStackToken {
                space: Space::EasternQuarry,
                token: CardStackToken::Good(Good::Stone),
            },
            CardEffect::AfterWorkerTakeCardStackToken {
                space: Space::CattleMarket,
                token: CardStackToken::Animal(Animal::Cattle),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, initial_tokens, CARD_ID};
    use crate::card_stack::{CardStackKey, CardStackToken};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, CardDefinition, CardEffect,
        CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Config, Game, Good, Player, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    /// Helper occupation dealt into seat 0's hand. It fires in the same After
    /// phase as B137 on the Vegetable Seeds space, so the engine has to ask for
    /// the trigger order (`ChooseTriggerOrder`) before either effect resolves.
    const ORDER_PROBE_CARD: &str = "B137_ORDER_PROBE";

    fn order_probe_definition() -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: ORDER_PROBE_CARD.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGain {
                space: Space::VegetableSeeds,
                good: Good::Wood,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// Build a three-player game whose seat 0 hand contains B137 as the first
    /// occupation. Other hands are filled with the remaining dealt cards so the
    /// game is a normal, fully dealt game rather than a synthetic fixture.
    fn game_with_b137(start_player: usize) -> Game {
        let mut set = card_set_for_game(3, true);
        set.definitions.push(order_probe_definition());
        // `CardState::from_hands` requires exactly seven occupations and seven
        // minor improvements per seat, so the B137 hand is filled from the
        // real 3-player pool instead of being handed a synthetic deck.
        let mut hands: Vec<Vec<String>> = vec![vec![CARD_ID.to_owned()], Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| {
                    card.kind == kind && card.id != CARD_ID && card.id != ORDER_PROBE_CARD
                })
                .map(|card| card.id.clone());
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                let dealt: Vec<String> = available.by_ref().take(7 - count).collect();
                hand.extend(dealt);
            }
        }
        // Seat 0 needs a second playable occupation for the trigger-order
        // scenario; the probe replaces one dealt occupation so every hand stays
        // a legal seven-plus-seven deal.
        let slot = hands[0]
            .iter()
            .position(|id| {
                id != CARD_ID
                    && set
                        .definition(id)
                        .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .expect("seat 0 keeps a second occupation for the order probe");
        hands[0][slot] = ORDER_PROBE_CARD.to_owned();
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 13_137,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            start_player,
        )
        .expect("three-player B137 game")
    }

    fn advance_to(game: &mut Game, round: u8) {
        while game.public.round < round {
            game.start_round().expect("advance the round");
        }
        assert_eq!(game.public.round, round);
    }

    fn tokens_on_card(game: &Game, card_id: &str) -> Vec<CardStackToken> {
        let key = CardStackKey {
            player: 0,
            card_id: card_id.to_owned(),
        };
        game.public
            .card_stacks
            .get(&key)
            .map(|stack| stack.items_bottom_to_top().to_vec())
            .unwrap_or_default()
    }

    fn play_b137(game: &mut Game) {
        advance_to(game, 1);
        assert_eq!(game.public.active_player, 0);
        assert!(game.cards.hands[0].iter().any(|id| id.as_str() == CARD_ID));
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD_ID.to_owned(),
            },
        })
        .expect("play B137 through the Lessons action");
    }

    fn supply(player: &Player, good: Good) -> u32 {
        player.supply.get(good)
    }

    #[test]
    fn b137_definition_is_a_three_player_occupation_with_four_tokens() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD_ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(matches!(
            definition.effects.first(),
            Some(CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            })
        ));
        let loaded = definition
            .effects
            .iter()
            .find_map(|effect| match effect {
                CardEffect::CardStackLoadMultiset { tokens } => Some(tokens.clone()),
                _ => None,
            })
            .expect("B137 loads its four tokens on play");
        assert_eq!(loaded, initial_tokens());
        let takes: Vec<(Space, CardStackToken)> = definition
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::AfterWorkerTakeCardStackToken { space, token } => {
                    Some((*space, token.clone()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            takes,
            vec![
                (Space::VegetableSeeds, CardStackToken::Good(Good::Vegetable)),
                (Space::PigMarket, CardStackToken::Animal(Animal::Boar)),
                (Space::EasternQuarry, CardStackToken::Good(Good::Stone)),
                (Space::CattleMarket, CardStackToken::Animal(Animal::Cattle)),
            ]
        );

        // Exactly one definition is collected, and the registry carries it.
        let collected = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == CARD_ID)
            .count();
        assert_eq!(collected, 1);
        assert!(default_registry().get_by_external(CARD_ID).is_some());

        // 2-player games never deal a MinimumPlayers(3) card.
        let set_2p: CardSet = card_set_for_game(2, true);
        assert!(!set_2p.definitions.iter().any(|card| card.id == CARD_ID));
        let set_3p: CardSet = card_set_for_game(3, true);
        assert!(set_3p.definitions.iter().any(|card| card.id == CARD_ID));
    }

    #[test]
    fn b137_real_lessons_play_loads_four_tokens_and_vegetable_space_takes_one() {
        let mut game = game_with_b137(0);
        play_b137(&mut game);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id.as_str() == CARD_ID));
        assert_eq!(tokens_on_card(&game, CARD_ID).len(), 4);

        // A non-matching space never touches the card.
        advance_to(&mut game, 10);
        let before = tokens_on_card(&game, CARD_ID).len();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("use Forest");
        assert_eq!(tokens_on_card(&game, CARD_ID).len(), before);

        // Vegetable Seeds is one of the round-8-11 cards: the space's own
        // vegetable plus the card's vegetable.
        advance_to(&mut game, 11);
        let vegetable_before = supply(&game.public.players[0], Good::Vegetable);
        game.apply(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .expect("use Vegetable Seeds");
        assert_eq!(
            supply(&game.public.players[0], Good::Vegetable),
            vegetable_before + 2
        );
        let tokens = tokens_on_card(&game, CARD_ID);
        assert_eq!(tokens.len(), 3);
        assert!(!tokens.contains(&CardStackToken::Good(Good::Vegetable)));

        // A second use of that revealed space takes nothing more.
        advance_to(&mut game, 12);
        let vegetable_second = supply(&game.public.players[0], Good::Vegetable);
        game.apply(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .expect("use Vegetable Seeds again");
        assert_eq!(
            supply(&game.public.players[0], Good::Vegetable),
            vegetable_second + 1
        );
        assert_eq!(tokens_on_card(&game, CARD_ID).len(), 3);
    }

    #[test]
    fn b137_real_eastern_quarry_takes_the_stone_token() {
        let mut game = game_with_b137(0);
        play_b137(&mut game);
        // Stage-2 Western Quarry sits on round spaces 5-7, not 8-11: using it
        // pays only its own accumulated stone and leaves all four B137 tokens
        // untouched.
        advance_to(&mut game, 7);
        let west_accum = game
            .public
            .accumulations
            .get(&Space::WesternQuarry)
            .copied()
            .unwrap_or(0);
        let stone_before_west = supply(&game.public.players[0], Good::Stone);
        game.apply(Action {
            space: Space::WesternQuarry,
            detail: Detail::None,
        })
        .expect("use Western Quarry");
        assert_eq!(
            supply(&game.public.players[0], Good::Stone) - stone_before_west,
            west_accum,
            "Western Quarry must not pay B137's stone token"
        );
        assert_eq!(tokens_on_card(&game, CARD_ID).len(), 4);
        assert!(tokens_on_card(&game, CARD_ID).contains(&CardStackToken::Good(Good::Stone)));

        // Another seat using a round 8-11 space never consumes seat 0's B137 tokens.
        advance_to(&mut game, 11);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 0 takes Forest");
        assert_eq!(game.public.active_player, 1);
        game.apply(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .expect("seat 1 takes Vegetable Seeds");
        assert_eq!(tokens_on_card(&game, CARD_ID).len(), 4);
        assert!(tokens_on_card(&game, CARD_ID).contains(&CardStackToken::Good(Good::Vegetable)));
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("seat 2 takes Clay Pit");
        assert_eq!(game.public.active_player, 0);

        // Cattle Market and Eastern Quarry are both stage-4 cards (round spaces
        // 10-11), so at round 11 Eastern Quarry is guaranteed face up and pays
        // its own accumulation plus B137's stone token.
        let east_accum = game
            .public
            .accumulations
            .get(&Space::EasternQuarry)
            .copied()
            .unwrap_or(0);
        let stone_before = supply(&game.public.players[0], Good::Stone);
        game.apply(Action {
            space: Space::EasternQuarry,
            detail: Detail::None,
        })
        .expect("use Eastern Quarry");
        let gained = supply(&game.public.players[0], Good::Stone) - stone_before;
        assert_eq!(
            gained,
            east_accum + 1,
            "Eastern Quarry pays its own accumulated stone plus 1 from B137"
        );
        assert_eq!(tokens_on_card(&game, CARD_ID).len(), 3);
        assert!(!tokens_on_card(&game, CARD_ID).contains(&CardStackToken::Good(Good::Stone)));
        assert!(tokens_on_card(&game, CARD_ID).contains(&CardStackToken::Good(Good::Vegetable)));
    }

    #[test]
    fn b137_real_pig_market_offers_animal_placement_and_places_the_boar() {
        let mut game = game_with_b137(0);
        play_b137(&mut game);
        advance_to(&mut game, 11);
        // The market spaces demand an explicit animal plan (`Detail::Animals`);
        // discard the whole accumulated pig pile so only B137's boar offer is
        // left to decide.
        let pigs = game
            .public
            .animal_accumulations
            .get(&Space::PigMarket)
            .copied()
            .unwrap_or(0);
        game.apply_with_decisions(Action {
            space: Space::PigMarket,
            detail: Detail::Animals(AnimalPlan::discard_all(Animal::Boar, pigs)),
        })
        .expect("use Pig Market");

        // Resolve any decision the space itself raises, then the B137 offer.
        let mut b137_offer = false;
        let mut guard = 0;
        while let Some(pending) = game.pending.clone() {
            guard += 1;
            assert!(guard < 8, "animal decisions terminate");
            let PendingKind::ChooseAnimalPlacement {
                animal,
                amount,
                source_card,
            } = pending.kind.clone()
            else {
                panic!("unexpected pending kind {:?}", pending.kind);
            };
            let plan = if source_card == CARD_ID {
                b137_offer = true;
                AnimalPlan {
                    animal,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }
            } else {
                AnimalPlan::discard_all(animal, amount)
            };
            game.resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement { plan })
                .expect("resolve animal placement");
        }
        assert!(b137_offer, "B137 offers the boar through the Web decision");
        assert_eq!(game.public.players[0].pet, Some(Animal::Boar));
        let tokens = tokens_on_card(&game, CARD_ID);
        assert_eq!(tokens.len(), 3);
        assert!(!tokens.contains(&CardStackToken::Animal(Animal::Boar)));
    }

    // Direct start_round calls leave no replay event. Finish each round with
    // recorded placements instead. The probe turn already used Day Laborer,
    // Fishing and Reed Bank, so keep those last in the filler order.
    fn play_until_round(game: &mut Game, target: u8) {
        while game.public.round < target {
            let round = game.public.round;
            for space in [
                Space::Forest,
                Space::ClayPit,
                Space::GrainSeeds,
                Space::ReedBank,
                Space::Fishing,
                Space::DayLaborer,
            ] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .expect("record a filler placement");
                if game.public.round != round {
                    break;
                }
            }
            assert_eq!(game.public.round, round + 1);
        }
    }

    #[test]
    fn b137_real_trigger_order_resume_and_save_replay_consume_the_token() {
        let mut game = game_with_b137(0);
        play_b137(&mut game);
        assert_eq!(tokens_on_card(&game, CARD_ID).len(), 4);

        // Round 3: earn food with Day Laborer, then play the order probe
        // through Lessons and pay its 1-food occupation fee. Other seats take
        // their own spaces so the turn order comes back to seat 0.
        play_until_round(&mut game, 3);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("use Day Laborer");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 1 uses Fishing");
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("seat 2 uses Reed Bank");
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: ORDER_PROBE_CARD.to_owned(),
            },
        })
        .expect("play the order probe through Lessons");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ORDER_PROBE_CARD));

        // Round 11 has the Vegetable Seeds card (round spaces 8-11) face up, so
        // B137 and the probe both trigger in the After phase.
        play_until_round(&mut game, 11);
        let vegetables_before = supply(&game.public.players[0], Good::Vegetable);
        let wood_before = supply(&game.public.players[0], Good::Wood);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::VegetableSeeds,
                detail: Detail::None,
            })
            .expect("use Vegetable Seeds");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "two After-phase triggers must ask for the order, got {transition:?}"
        );

        let pending = game.pending.clone().expect("an order decision is recorded");
        let b137_slot = match &pending.kind {
            PendingKind::ChooseTriggerOrder { triggers, .. } => {
                assert_eq!(triggers.len(), 2, "B137 and the probe are both offered");
                triggers
                    .iter()
                    .position(|(card, _, _)| card == CARD_ID)
                    .expect("B137 is one of the offered triggers")
            }
            other => panic!("expected ChooseTriggerOrder, got: {other:?}"),
        };

        // The paused state, including the on-card multiset, must survive the
        // real save/restore path the web client uses before the resume fires.
        let json = game.save_json().expect("save the paused game");
        let mut game = Game::load_json(&json).expect("load the paused game");
        assert_eq!(
            tokens_on_card(&game, CARD_ID).len(),
            4,
            "the card stack survives save/restore"
        );

        let mut chosen = vec![b137_slot];
        chosen.extend((0..2).filter(|slot| *slot != b137_slot));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: chosen,
            })
            .expect("resolve the trigger order");
        assert!(
            matches!(transition, Transition::Completed),
            "the resumed chain completes, got {transition:?}"
        );
        assert!(!game.has_pending());

        // B137 takes its vegetable token and the ordered sibling effect still
        // runs after the resume.
        let tokens = tokens_on_card(&game, CARD_ID);
        assert_eq!(tokens.len(), 3);
        assert!(!tokens.contains(&CardStackToken::Good(Good::Vegetable)));
        assert_eq!(
            supply(&game.public.players[0], Good::Vegetable),
            vegetables_before + 2,
            "the space's vegetable plus B137's vegetable"
        );
        assert_eq!(
            supply(&game.public.players[0], Good::Wood),
            wood_before + 1,
            "the second ordered effect still resolves"
        );
    }
}
