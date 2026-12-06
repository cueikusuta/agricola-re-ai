//! Chapter 4 end-to-end: the round-space placement cards played through the
//! engine (`Game::apply`), collected across round boundaries, and preserved
//! by save/load and replay.
//!
//! These cases drive the production path the players use — a Meeting Place
//! "Minor Improvement" action for the play, `Game::start_round` for the
//! collection — so the placement/collection pair is verified where it
//! actually fires, including the round-keyed schedule that keeps the
//! deliveries alive across saves and replays.
//!
//! A two-player game places four workers per round (two per seat) in
//! alternating turn order (seat0, seat1, seat0, seat1), and a worker may
//! only enter a space that is still unused. Every filler round below uses
//! non-food spaces (wood / clay / reed / grain), so the only food that can
//! appear comes from the card's scheduled collection.

use agricola_re_ai::cards::verified_band_a_cards;
use agricola_re_ai::cards::verified_band_b_cards;
use agricola_re_ai::cards::verified_band_d_cards;
use agricola_re_ai::cards::{verified_basic_card_set, CardDefinition, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Player, RoundCard, Space};

/// The five chapter cards, all minor improvements.
fn chapter_cards() -> Vec<CardDefinition> {
    let mut cards = verified_band_a_cards();
    cards.extend(verified_band_b_cards());
    cards.extend(verified_band_d_cards());
    cards
        .into_iter()
        .filter(|card| matches!(card.id.as_str(), "A019" | "A044" | "A047" | "B020" | "D043"))
        .collect()
}

/// A two-player game whose first seat starts with `card_id` in hand.
fn game_with_chapter_card(card_id: &str, seed: u64) -> (Game, Vec<Vec<String>>) {
    game_with_chapter_card_modifier(card_id, seed, |_| {})
}

fn game_with_chapter_card_modifier(
    card_id: &str,
    seed: u64,
    modify: impl FnOnce(&mut Vec<CardDefinition>),
) -> (Game, Vec<Vec<String>>) {
    let mut definitions = verified_basic_card_set(2)
        .expect("basic set")
        .definitions
        .into_iter()
        .filter(|c| c.id != card_id)
        .collect::<Vec<_>>();
    definitions.extend(chapter_cards());
    modify(&mut definitions);
    let card_set = CardSet { definitions };
    let mut occupations = card_set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect::<Vec<_>>();
    let minors = card_set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != card_id)
        .map(|c| c.id.clone())
        .collect::<Vec<_>>();
    occupations.truncate(14);
    let mut hands = vec![occupations[..7].to_vec(), occupations[7..14].to_vec()];
    hands[0].push(card_id.to_owned());
    hands[0].extend(minors[..6].iter().cloned());
    hands[1].extend(minors[6..13].iter().cloned());
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let game = Game::with_cards_and_hands_with_start_player(config, card_set, hands.clone(), 0)
        .expect("chapter game must build");
    (game, hands)
}

#[test]
fn fixture_round_space_decision_survives_save_resume_and_replay() {
    use agricola_re_ai::cards::{CardEffect, RoundSpaceTargets};
    use agricola_re_ai::model::{RoundSpaceAction, RoundSpacePayload};
    use agricola_re_ai::pending::{PendingResolution, Transition};
    let (mut game, hands) = game_with_chapter_card_modifier("A019", 0, |definitions| {
        let card = definitions.iter_mut().find(|c| c.id == "A019").unwrap();
        card.cost.clear();
        card.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![1]),
            payloads: vec![RoundSpacePayload::FieldTile],
            action: Some(RoundSpaceAction::Plow { food_cost: 0 }),
            from_supply: false,
        }];
    });
    apply0(&mut game, Space::MeetingPlace, play_minor("A019"));
    apply0(&mut game, Space::Forest, none());
    apply0(&mut game, Space::ReedBank, none());
    let paused = game
        .apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: none(),
        })
        .unwrap();
    assert!(matches!(paused, Transition::Paused(_)));
    assert_eq!(game.public.round, 2);
    assert!(game.public.players[0]
        .round_space_deliveries
        .contains_key(&2));
    let saved = game.save_json().unwrap();
    let mut loaded = Game::load_json(&saved).unwrap();
    assert_eq!(loaded.pending(), game.pending());
    let decision = PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(Detail::Plow { cell: 1 }),
    };
    assert!(matches!(
        loaded.resolve_pending_and_resume(decision).unwrap(),
        Transition::Completed
    ));
    assert_eq!(loaded.public.players[0].fields(), 1);
    let event = loaded.log.events.last().unwrap();
    assert_eq!(
        event.payload["PendingResolution"]["round_space"]["round"],
        2
    );
    assert_eq!(
        event.payload["PendingResolution"]["round_space"]["delivery"]["card_id"],
        "A019"
    );
    let replay = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        Some(hands),
        Some(0),
        &loaded.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, loaded.public);
    assert_eq!(replay.integrity_hash(), loaded.integrity_hash());
    let mut altered = loaded.log.events.clone();
    altered.last_mut().unwrap().payload["PendingResolution"]["round_space"]["delivery"]
        ["card_id"] = serde_json::json!("wrong");
    assert!(Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        Some(0),
        &altered,
    )
    .is_err());
}

#[test]
fn fixture_a089_owner_selects_stables_and_replay_recreates_selection() {
    use agricola_re_ai::cards::{CardEffect, RoundSpaceTargets};
    use agricola_re_ai::model::{RoundSpaceAction, RoundSpacePayload};
    use agricola_re_ai::pending::{PendingResolution, Transition};
    let (mut game, hands) = game_with_chapter_card_modifier("A019", 0, |definitions| {
        let card = definitions.iter_mut().find(|c| c.id == "A019").unwrap();
        card.cost.clear();
        card.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::ChooseOffsets {
                offsets: vec![3, 6, 9],
                min: 0,
                max: 3,
            },
            payloads: vec![RoundSpacePayload::Stable],
            action: Some(RoundSpaceAction::BuildStable),
            from_supply: true,
        }];
    });
    let before = game.state_hash();
    let selection = |rounds| Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorWithRoundSpaces {
            card_id: "A019".into(),
            rounds,
        },
    };
    assert!(game.apply_with_decisions(selection(vec![4, 4])).is_err());
    assert_eq!(game.state_hash(), before);
    assert!(matches!(
        game.apply_with_decisions(selection(vec![4, 10])).unwrap(),
        Transition::Completed
    ));
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "A019"),
        vec![4, 10]
    );
    assert_eq!(game.public.players[0].stables_committed(), 2);
    apply0(&mut game, Space::Forest, none());
    apply0(&mut game, Space::ReedBank, none());
    apply0(&mut game, Space::ClayPit, none());
    filler_round(&mut game);
    apply0(&mut game, Space::Forest, none());
    apply0(&mut game, Space::ClayPit, none());
    apply0(&mut game, Space::ReedBank, none());
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::GrainSeeds,
            detail: none()
        })
        .unwrap(),
        Transition::Paused(_)
    ));
    assert!(matches!(
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::Build {
                rooms: vec![],
                stables: vec![1]
            })
        })
        .unwrap(),
        Transition::Completed
    ));
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

fn fixture_round_space_granted_card(occupation: bool) {
    use agricola_re_ai::cards::{CardEffect, RoundSpaceTargets};
    use agricola_re_ai::model::{
        Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload,
    };
    use agricola_re_ai::pending::{PendingResolution, Transition};
    let (mut game, hands) = game_with_chapter_card_modifier("A019", 0, |definitions| {
        for card in definitions.iter_mut() {
            card.cost.clear();
            if occupation && card.kind == CardKind::Occupation {
                card.cost.push((Good::Food, 1));
            }
            if card.id != "A019" {
                card.effects.clear();
            }
        }
        let card = definitions.iter_mut().find(|c| c.id == "A019").unwrap();
        card.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(if occupation { vec![3] } else { vec![1] }),
            payloads: vec![if occupation {
                RoundSpacePayload::Marker
            } else {
                RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1,
                }
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![if occupation {
                    RoundSpaceGrantedAction::FreeOccupation
                } else {
                    RoundSpaceGrantedAction::MinorImprovement
                }],
            }),
            from_supply: false,
        }];
    });
    let kind = if occupation {
        CardKind::Occupation
    } else {
        CardKind::MinorImprovement
    };
    let target = game.cards.hands[0]
        .iter()
        .find(|id| {
            id.as_str() != "A019"
                && game
                    .card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == kind)
        })
        .unwrap()
        .clone();
    apply0(&mut game, Space::MeetingPlace, play_minor("A019"));
    apply0(&mut game, Space::Forest, none());
    apply0(&mut game, Space::ReedBank, none());
    if occupation {
        apply0(&mut game, Space::ClayPit, none());
        filler_round(&mut game);
        apply0(&mut game, Space::Forest, none());
        apply0(&mut game, Space::ClayPit, none());
        apply0(&mut game, Space::ReedBank, none());
    }
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: if occupation {
                Space::GrainSeeds
            } else {
                Space::ClayPit
            },
            detail: none()
        })
        .unwrap(),
        Transition::Paused(_)
    ));
    let stock = game.public.players[0].supply.clone();
    let detail = if occupation {
        Detail::PlayOccupation {
            card_id: target.clone(),
        }
    } else {
        Detail::PlayMinor {
            card_id: target.clone(),
        }
    };
    assert!(matches!(
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(detail)
        })
        .unwrap(),
        Transition::Completed
    ));
    assert!(game.public.players[0].played_cards.contains(&target));
    assert_eq!(
        game.public.players[0].supply.food,
        stock.food - u32::from(occupation)
    );
    if !occupation {
        assert_eq!(game.public.players[0].supply.wood, stock.wood + 1);
    }
    assert_eq!(game.public.workers_placed, vec![0, 0]);
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

#[test]
fn fixture_b096_wood_then_minor_improvement() {
    fixture_round_space_granted_card(false);
}

#[test]
fn fixture_e028_free_occupation() {
    fixture_round_space_granted_card(true);
}

#[test]
fn fixture_e028_can_play_an_occupation_with_its_own_round_choice() {
    use agricola_re_ai::cards::{CardEffect, RoundSpaceTargets};
    use agricola_re_ai::model::{RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};
    use agricola_re_ai::pending::{PendingResolution, Transition};
    let (mut game, hands) = game_with_chapter_card_modifier("A019", 0, |defs| {
        for card in defs
            .iter_mut()
            .filter(|card| card.kind == CardKind::Occupation)
        {
            card.cost.clear();
            card.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::ChooseOffsets {
                    offsets: vec![3],
                    min: 0,
                    max: 1,
                },
                payloads: vec![RoundSpacePayload::Stable],
                action: Some(RoundSpaceAction::BuildStable),
                from_supply: true,
            }];
        }
        let source = defs.iter_mut().find(|c| c.id == "A019").unwrap();
        source.cost.clear();
        source.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![1]),
            payloads: vec![RoundSpacePayload::Marker],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::FreeOccupation],
            }),
            from_supply: false,
        }];
    });
    let occupation = hands[0]
        .iter()
        .find(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|c| c.kind == CardKind::Occupation)
        })
        .unwrap()
        .clone();
    apply0(&mut game, Space::MeetingPlace, play_minor("A019"));
    apply0(&mut game, Space::Forest, none());
    apply0(&mut game, Space::ReedBank, none());
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: none()
        })
        .unwrap(),
        Transition::Paused(_)
    ));
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(Detail::PlayOccupationWithRoundSpaces {
            card_id: occupation.clone(),
            rounds: vec![5],
        }),
    })
    .unwrap();
    assert_eq!(
        scheduled_rounds(&game.public.players[0], &occupation),
        vec![5]
    );
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

#[test]
fn fixture_a089_policy_produces_a_legal_round_selection() {
    use agricola_re_ai::cards::{CardEffect, RoundSpaceTargets};
    use agricola_re_ai::model::{RoundSpaceAction, RoundSpacePayload};
    use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};
    let (mut game, _) = game_with_chapter_card_modifier("A019", 0, |defs| {
        for card in defs
            .iter_mut()
            .filter(|card| card.kind == CardKind::Occupation)
        {
            card.cost.clear();
            card.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::ChooseOffsets {
                    offsets: vec![3, 6, 9],
                    min: 0,
                    max: 3,
                },
                payloads: vec![RoundSpacePayload::Stable],
                action: Some(RoundSpaceAction::BuildStable),
                from_supply: true,
            }];
        }
    });
    let obs = game.observation(0).unwrap();
    let action = SimpleDetails.produce(&obs, Space::Lessons).unwrap();
    assert!(
        matches!(&action.detail, Detail::PlayOccupationWithRoundSpaces { rounds, .. } if rounds == &[4, 7, 10])
    );
    game.apply_with_decisions(action).unwrap();
    assert_eq!(game.public.players[0].stables_committed(), 3);
}

#[test]
fn fixture_b093_consecutive_food_reservations_recover_independently() {
    use agricola_re_ai::cards::{CardEffect, RoundSpaceTargets};
    use agricola_re_ai::model::{
        Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload,
    };
    use agricola_re_ai::pending::{PendingResolution, Transition};
    let (mut game, hands) = game_with_chapter_card_modifier("A019", 0, |defs| {
        let card = defs.iter_mut().find(|c| c.id == "A019").unwrap();
        card.cost.clear();
        card.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::ChooseConsecutive { min: 2, max: 4 },
            payloads: vec![RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::Sow, RoundSpaceGrantedAction::Fence],
            }),
            from_supply: true,
        }];
    });
    let start_food = game.public.players[0].supply.food;
    game.apply_with_decisions(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorWithRoundSpaces {
            card_id: "A019".into(),
            rounds: vec![2, 3],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, start_food - 2);
    apply0(&mut game, Space::Forest, none());
    apply0(&mut game, Space::ReedBank, none());
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: none()
        })
        .unwrap(),
        Transition::Paused(_)
    ));
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry: 0,
        detail: None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, start_food - 1);
    assert_eq!(scheduled_rounds(&game.public.players[0], "A019"), vec![3]);
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

#[test]
fn fixture_b096_places_on_next_two_odd_rounds_at_play() {
    use agricola_re_ai::cards::{CardEffect, RoundSpaceTargets};
    use agricola_re_ai::model::{
        Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload,
    };
    let (mut game, hands) = game_with_chapter_card_modifier("A019", 0, |defs| {
        let card = defs.iter_mut().find(|c| c.id == "A019").unwrap();
        card.cost.clear();
        card.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::NextOdd { count: 2 },
            payloads: vec![RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 1,
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::MinorImprovement],
            }),
            from_supply: false,
        }];
    });
    game.apply_with_decisions(Action {
        space: Space::MeetingPlace,
        detail: play_minor("A019"),
    })
    .unwrap();
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "A019"),
        vec![3, 5]
    );
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

fn apply0(game: &mut Game, space: Space, detail: Detail) {
    let player = game.public.active_player;
    let round = game.public.round;
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("round {round} player {player} {space:?} must be legal: {e}"));
}

fn scheduled_rounds(player: &Player, card_id: &str) -> Vec<u8> {
    let mut rounds: Vec<u8> = player
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == card_id))
        .map(|(round, _)| *round)
        .collect();
    rounds.sort_unstable();
    rounds
}

/// One full round: four actions on distinct spaces, in engine turn order
/// (seat0, seat1, seat0, seat1).
fn run_round(game: &mut Game, actions: [(Space, Detail); 4]) {
    for (space, detail) in actions {
        apply0(game, space, detail);
    }
}

fn none() -> Detail {
    Detail::None
}

fn play_minor(card_id: &str) -> Detail {
    Detail::PlayMinor {
        card_id: card_id.to_owned(),
    }
}

/// The food-free filler round: gather wood / clay / reed / grain.
fn filler_round(game: &mut Game) {
    run_round(
        game,
        [
            (Space::Forest, none()),
            (Space::ClayPit, none()),
            (Space::ReedBank, none()),
            (Space::GrainSeeds, none()),
        ],
    );
}

/// Up to `count` occupation ids among `hand`.
fn hand_occupations(game: &Game, hand: &[String], count: usize) -> Vec<String> {
    let mut ids = Vec::new();
    for id in hand {
        if ids.len() >= count {
            break;
        }
        if let Some(card) = game.card_set.definition(id) {
            if card.kind == CardKind::Occupation {
                ids.push(id.clone());
            }
        }
    }
    ids
}

#[test]
fn a044_engine_play_collects_food_over_three_round_starts() {
    let (mut game, hands) = game_with_chapter_card("A044", 0);
    // A044 prints 条件「ちょうど職業2」, so the start seat really plays two
    // occupations first. `Lessons` is the only occupation space (two players),
    // so the two plays land in rounds 1 and 2, each answered by the opponent.
    let seat0_occupations = hand_occupations(&game, &hands[0], 2);
    assert_eq!(
        seat0_occupations.len(),
        2,
        "the dealt hand holds 2 occupations"
    );
    run_round(
        &mut game,
        [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: seat0_occupations[0].clone(),
                },
            ),
            (Space::ClayPit, none()),
            (Space::Forest, none()),
            (Space::GrainSeeds, none()),
        ],
    );
    assert_eq!(game.public.round, 2, "round 1 complete");
    // The round-1 harvest is not in this range; the two-player round needs
    // four placements, so the second occupation opens round 2, and Forest
    // gathers the 1 wood A044 costs.
    run_round(
        &mut game,
        [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: seat0_occupations[1].clone(),
                },
            ),
            (Space::Forest, none()),
            (Space::Fishing, none()),
            (Space::DayLaborer, none()),
        ],
    );
    assert_eq!(game.public.round, 3, "round 2 complete");
    assert_eq!(
        game.public.players[0].played_cards.len(),
        2,
        "two occupations are in front, so the exactly-2 condition holds"
    );
    // Round 2 is a harvest round, so its feeding payment moves the food
    // stock; the schedule (not the stock) identifies what A044 collects, and
    // the first deliverable is still one food. Re-anchor the comparison on the
    // stock after the harvest settled.
    let after_occupations_food = game.public.players[0].supply.food;

    // Round 3: seat0 plays A044 through the Meeting Place. Round 3 + 1/2/3
    // puts the three deliveries on rounds 4/5/6, and the round-4 start
    // collects the first one as soon as round 3 closes.
    run_round(
        &mut game,
        [
            (Space::MeetingPlace, play_minor("A044")),
            // No-food spaces only, so the post-play food delta is A044's own.
            (Space::Forest, none()),
            (Space::ClayPit, none()),
            (Space::ReedBank, none()),
        ],
    );
    assert!(game.public.players[0]
        .played_cards
        .contains(&"A044".to_owned()));
    assert_eq!(game.public.round, 4, "round 3 complete");
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "A044"),
        vec![5, 6],
        "the round-4 delivery is already collected"
    );
    assert_eq!(
        game.public.players[0].supply.food,
        after_occupations_food + 1,
        "the round-4 start collects the first scheduled food"
    );

    // Round 4 closes into round 5: the second delivery is collected. Round 4
    // is a harvest round, so the feeding payment also moves the food stock;
    // the schedule is what identifies the card's collection here.
    filler_round(&mut game);
    assert_eq!(game.public.round, 5, "the second scheduled round opened");
    assert_eq!(scheduled_rounds(&game.public.players[0], "A044"), vec![6]);

    // Save/load: the surviving schedule and the food both survive.
    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load");
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(scheduled_rounds(&loaded.public.players[0], "A044"), vec![6]);

    // Round 5 closes into round 6: the last delivery is collected.
    filler_round(&mut game);
    assert_eq!(game.public.round, 6);
    assert!(game.public.players[0].round_space_deliveries.is_empty());

    // A later round start pays nothing more.
    filler_round(&mut game);
    assert_eq!(game.public.round, 7);
    assert!(game.public.players[0].round_space_deliveries.is_empty());

    // Replay from the event log reconstructs the same state: the play is
    // re-executed once, every collection is not doubled. The replay uses the
    // same drafted hands (a seed re-deal would deal different cards).
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("replay");
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(
        scheduled_rounds(&replay.public.players[0], "A044").len(),
        0,
        "every scheduled round was collected exactly once"
    );
}

#[test]
fn a019_engine_play_plows_the_field_at_the_marked_round() {
    let (mut game, _hands) = game_with_chapter_card("A019", 0);
    // Round 1: seat0 takes the wood A019 costs.
    filler_round(&mut game);
    assert_eq!(game.public.round, 2);

    // Round 2: seat0 plays A019 — the tile lands on round 2 + 5 = 7.
    run_round(
        &mut game,
        [
            (Space::MeetingPlace, play_minor("A019")),
            (Space::Forest, none()),
            (Space::ReedBank, none()),
            (Space::ClayPit, none()),
        ],
    );
    assert_eq!(game.public.round, 3);
    assert_eq!(scheduled_rounds(&game.public.players[0], "A019"), vec![7]);
    assert_eq!(
        game.public.players[0].fields(),
        0,
        "the tile is placed on the round space, not on the farm yet"
    );

    // Rounds 3..6: both seats place two workers each round, so every round
    // closes into the next one until the marked round opens.
    for _ in 3..=6 {
        filler_round(&mut game);
    }
    assert_eq!(game.public.round, 7, "the marked round opened");
    assert_eq!(
        game.public.players[0].fields(),
        1,
        "the round-7 start plows the placed tile"
    );
    assert!(!game.public.players[0]
        .round_space_deliveries
        .contains_key(&7));

    // The plowed field and the emptied schedule survive save/load.
    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load");
    assert_eq!(loaded.public.players[0].fields(), 1);
    assert!(loaded.public.players[0].round_space_deliveries.is_empty());
    assert_eq!(loaded.state_hash(), game.state_hash());
}

#[test]
fn a047_engine_play_schedules_by_the_fences_built_before_the_play() {
    let (mut game, _hands) = game_with_chapter_card("A047", 0);
    // Rounds 1 and 2: seat0 gathers the wood needed for a one-cell pasture
    // (four fence segments) plus A047's own 1-wood cost.
    filler_round(&mut game);
    assert_eq!(game.public.round, 2);
    filler_round(&mut game);
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.wood, 6, "six wood in hand");
    assert!(
        game.public.revealed.contains(&RoundCard::Fencing),
        "the Fencing round space must be on the board by round 3 for seed 0"
    );

    // Round 3: seat0 fences cell 14 (four segments, 4 wood); seat1 spends
    // its two workers on non-food spaces.
    run_round(
        &mut game,
        [
            (
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![14]],
                    clay_segments: 0,
                },
            ),
            (Space::Forest, none()),
            (Space::GrainSeeds, none()),
            (Space::ClayPit, none()),
        ],
    );
    assert_eq!(game.public.round, 4);
    assert_eq!(
        game.public.players[0].fences.len(),
        4,
        "a single-cell pasture adds four fence segments"
    );

    // Round 4: seat0 plays A047 for 1 wood. Four fences built before the
    // play schedule four rounds: 5, 6, 7, 8 — the round-5 start collects
    // the first, leaving 6/7/8.
    run_round(
        &mut game,
        [
            (Space::MeetingPlace, play_minor("A047")),
            (Space::Forest, none()),
            (Space::ReedBank, none()),
            (Space::GrainSeeds, none()),
        ],
    );
    assert_eq!(game.public.round, 5, "the first scheduled round opened");
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "A047"),
        vec![6, 7, 8],
        "round 5 was collected, the rest remain"
    );
    assert_eq!(
        game.public.players[0].supply.food, 1,
        "one food per built fence, collected one round at a time"
    );

    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load");
    assert_eq!(loaded.public.players[0].supply.food, 1);
    assert_eq!(
        scheduled_rounds(&loaded.public.players[0], "A047"),
        vec![6, 7, 8]
    );
    assert_eq!(loaded.state_hash(), game.state_hash());

    // Round 5 closes into round 6: the second fence food is collected.
    filler_round(&mut game);
    assert_eq!(game.public.round, 6);
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "A047"),
        vec![7, 8]
    );
}
