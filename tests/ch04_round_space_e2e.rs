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
    let is_occupation = card_set
        .definition(card_id)
        .expect("fixture card must exist")
        .kind
        == CardKind::Occupation;
    let occupations = card_set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && c.id != card_id)
        .map(|c| c.id.clone())
        .collect::<Vec<_>>();
    let minors = card_set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != card_id)
        .map(|c| c.id.clone())
        .collect::<Vec<_>>();
    let occupations_for_owner = if is_occupation { 6 } else { 7 };
    let minors_for_owner = if is_occupation { 7 } else { 6 };
    let mut hands = vec![
        occupations[..occupations_for_owner].to_vec(),
        occupations[occupations_for_owner..occupations_for_owner + 7].to_vec(),
    ];
    hands[0].push(card_id.to_owned());
    hands[0].extend(minors[..minors_for_owner].iter().cloned());
    hands[1].extend(
        minors[minors_for_owner..minors_for_owner + 7]
            .iter()
            .cloned(),
    );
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
    use agricola_re_ai::hard_cluster_2_ops::cluster_two_cards;
    use agricola_re_ai::pending::{PendingResolution, Transition};

    let (mut game, hands) = game_with_chapter_card_modifier("A089", 0, |definitions| {
        definitions.extend(
            cluster_two_cards()
                .into_iter()
                .filter(|card| card.id == "A089"),
        );
    });
    let before = game.state_hash();
    let selection = |rounds| Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationWithRoundSpaces {
            card_id: "A089".into(),
            rounds,
        },
    };
    assert!(game.apply_with_decisions(selection(vec![4, 4])).is_err());
    assert!(game.apply_with_decisions(selection(vec![4, 6])).is_err());
    assert!(game.apply_with_decisions(selection(vec![4, 15])).is_err());
    assert_eq!(game.state_hash(), before);
    let mut declined = game.clone();
    assert!(matches!(
        declined.apply_with_decisions(selection(vec![])).unwrap(),
        Transition::Completed
    ));
    assert!(scheduled_rounds(&declined.public.players[0], "A089").is_empty());
    assert!(matches!(
        game.apply_with_decisions(selection(vec![4, 10])).unwrap(),
        Transition::Completed
    ));
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "A089"),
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

#[test]
fn a044_engine_play_collects_food_over_three_round_starts() {
    let (mut game, hands) = game_with_chapter_card("A044", 0);
    let occs: Vec<String> = hands[0]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .map(|c| c.kind == CardKind::Occupation)
                .unwrap_or(false)
        })
        .take(2)
        .cloned()
        .collect();
    assert_eq!(occs.len(), 2, "seat 0 needs 2 filler occupations for A044");
    let base_food = game.public.players[0].supply.food;
    run_round(
        &mut game,
        [
            (Space::Forest, none()),
            (Space::ClayPit, none()),
            (
                Space::Lessons,
                agricola_re_ai::engine::Detail::PlayOccupation {
                    card_id: occs[0].clone(),
                },
            ),
            (Space::ReedBank, none()),
        ],
    );
    assert_eq!(game.public.round, 2, "round 1 complete");
    assert_eq!(
        game.public.players[0].supply.food, base_food,
        "no food granted yet"
    );
    let expected_base = base_food - 1;
    run_round(
        &mut game,
        [
            (
                Space::Lessons,
                agricola_re_ai::engine::Detail::PlayOccupation {
                    card_id: occs[1].clone(),
                },
            ),
            (Space::Forest, none()),
            (Space::MeetingPlace, play_minor("A044")),
            (Space::ClayPit, none()),
        ],
    );
    assert_eq!(game.public.round, 3, "round 2 complete");
    assert!(game.public.players[0]
        .played_cards
        .contains(&"A044".to_owned()));
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "A044"),
        vec![4, 5],
        "the round-3 delivery is already collected"
    );
    assert_eq!(
        game.public.players[0].supply.food,
        expected_base + 1,
        "the round-3 start collects the first scheduled food"
    );
    filler_round(&mut game);
    assert_eq!(game.public.round, 4, "the second scheduled round opened");
    assert_eq!(game.public.players[0].supply.food, expected_base + 2);
    assert_eq!(scheduled_rounds(&game.public.players[0], "A044"), vec![5]);
    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load");
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(loaded.public.players[0].supply.food, expected_base + 2);
    assert_eq!(scheduled_rounds(&loaded.public.players[0], "A044"), vec![5]);

    // Round 4 closes into round 5: the last delivery is collected. Round 4
    // is a harvest round, so its feeding payment also moves the food stock;
    // the schedule is what identifies the card's collection here.
    filler_round(&mut game);
    assert_eq!(game.public.round, 5);
    assert!(game.public.players[0].round_space_deliveries.is_empty());

    // A later round start pays nothing more.
    filler_round(&mut game);
    assert_eq!(game.public.round, 6);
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

/// #687: real C-deck cards use the same public schedule as the chapter cards.
/// The two players each have one occupation and one minor in their starting
/// hands, plus six unrelated cards of each kind to complete the deal.
#[test]
fn c_deck_deliveries_keep_owners_across_save_replay_and_pre_well_judgment() {
    use agricola_re_ai::cards::verified_band_c_cards;

    let mut set = verified_basic_card_set(2).unwrap();
    let mut hands = vec![
        vec!["C118".to_owned(), "C074".to_owned()],
        vec!["C111".to_owned(), "C077".to_owned()],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
        for hand in &mut hands {
            hand.extend(cards.by_ref().take(6).map(|c| c.id.clone()));
        }
    }
    set.definitions.extend(
        verified_band_c_cards()
            .into_iter()
            .filter(|c| matches!(c.id.as_str(), "C118" | "C074" | "C111" | "C077")),
    );
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
        hands.clone(),
        0,
    )
    .unwrap();
    let occupation = |id: &str| Detail::PlayOccupation {
        card_id: id.to_owned(),
    };
    run_round(
        &mut game,
        [
            (Space::Lessons, occupation("C118")),
            (Space::MeetingPlace, play_minor("C077")),
            (Space::ReedBank, none()),
            (Space::DayLaborer, none()),
        ],
    );
    // Seat 1 took Meeting Place, so it acts first in round 2.
    assert_eq!(game.public.active_player, 1);
    run_round(
        &mut game,
        [
            (Space::Lessons, occupation("C111")),
            (Space::MeetingPlace, play_minor("C074")),
            (Space::Forest, none()),
            (Space::ReedBank, none()),
        ],
    );
    assert_eq!(game.public.round, 3);
    for viewer in 0..2 {
        let obs = game.observation(viewer).unwrap();
        for owner in 0..2 {
            assert_eq!(
                obs.public.players[owner].round_space_deliveries,
                game.public.players[owner].round_space_deliveries
            );
        }
    }
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "C074"),
        [4, 6, 8, 10, 12, 14]
    );
    assert_eq!(scheduled_rounds(&game.public.players[0], "C118"), [4, 5, 6]);
    assert_eq!(scheduled_rounds(&game.public.players[1], "C077"), [4]);
    let mut restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.integrity_hash(), game.integrity_hash());
    // No wood or clay from these placements: round 4 pays both wood cards
    // to seat 0 and only the last clay to seat 1, once each.
    let finish_round_three = |game: &mut Game| {
        run_round(
            game,
            [
                (Space::ReedBank, none()),
                (Space::GrainSeeds, none()),
                (Space::DayLaborer, none()),
                (Space::Farmland, Detail::Plow { cell: 2 }),
            ],
        )
    };
    let mut boundary = restored.clone();
    finish_round_three(&mut game);
    finish_round_three(&mut restored);
    assert_eq!(game.public.round, 4);
    let first = &game.public.players[0];
    let second = &game.public.players[1];
    assert_eq!((first.supply.wood, first.supply.clay), (4, 0));
    assert_eq!(second.supply.clay, 3);
    assert_eq!(second.supply.wood, boundary.public.players[1].supply.wood);
    assert_eq!(scheduled_rounds(first, "C074"), [6, 8, 10, 12, 14]);
    assert_eq!(scheduled_rounds(first, "C118"), [5, 6]);
    assert!(second.round_space_deliveries.is_empty());
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    for other in [restored, replay] {
        assert_eq!(other.public, game.public);
        assert_eq!(other.state_hash(), game.state_hash());
        assert_eq!(other.integrity_hash(), game.integrity_hash());
    }

    // As in c111_well_food_timing, set up the threshold in an isolated
    // copy. Seat 1 starts one food short and may only receive the well food.
    boundary.public.players[1].supply.food = 3;
    boundary.delayed_well.entry(4).or_default().push(1);
    boundary
        .public
        .well_food_schedule
        .entry(4)
        .or_default()
        .push(1);
    finish_round_three(&mut boundary);
    assert_eq!(boundary.public.players[1].supply.food, 4);
    assert_eq!(boundary.public.players[1].supply.clay, 3);
    assert_eq!(boundary.public.players[0].supply.wood, 4);
}

#[test]
fn c_deck_delivery_targets_stop_at_round_fourteen_in_the_experimental_pool() {
    use agricola_re_ai::cards::{card_set_for_game, CardEffect};

    let player = Player::new(0, 0);
    for players in 2..=4 {
        let official = card_set_for_game(players, false);
        let experimental = card_set_for_game(players, true);
        for id in ["C074", "C077", "C078", "C079", "C118"] {
            assert!(
                official.definition(id).is_none(),
                "unexpected official {id}"
            );
            let def = experimental.definition(id).unwrap();
            let targets = def
                .effects
                .iter()
                .find_map(|effect| match effect {
                    CardEffect::OnPlayPlaceOnRoundSpaces { targets, .. } => Some(targets),
                    _ => None,
                })
                .expect("missing round-space placement");
            for now in 1u8..=14 {
                let due = targets
                    .resolve(now, &player)
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>();
                let expected = ((now + 1)..=14)
                    .filter(|round| match id {
                        "C074" | "C079" => round % 2 == 0,
                        "C077" => round - now <= 3,
                        "C078" => [5, 7, 9, 11, 13].contains(&(round - now)),
                        "C118" => round - now <= 5,
                        _ => unreachable!(),
                    })
                    .collect::<Vec<_>>();
                assert_eq!(due, expected, "{players}p {id} played in round {now}");
            }
        }
    }
}

/// The first game puts two owners' resources on R6 (also C118's final
/// wood) through R14. Playing C078 in R6 instead leaves just R11 and R13.
#[test]
fn c078_and_c079_pay_their_own_schedules_through_the_last_harvest() {
    use agricola_re_ai::cards::card_set_for_game;

    for (toad_round, reed_rounds) in [(1, vec![6, 8, 10, 12, 14]), (6, vec![11, 13])] {
        let set = card_set_for_game(2, true);
        let mut hands = vec![
            vec!["C078".to_owned()],
            vec!["C118".to_owned(), "C111".to_owned(), "C079".to_owned()],
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut filler = set.definitions.iter().filter(|card| {
                card.kind == kind && !matches!(card.id.as_str(), "C078" | "C079" | "C111" | "C118")
            });
            for hand in &mut hands {
                let held = hand
                    .iter()
                    .filter(|id| set.definition(id).unwrap().kind == kind)
                    .count();
                hand.extend(filler.by_ref().take(7 - held).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands.clone(),
            0,
        )
        .unwrap();
        let occupation = |id: &str| Detail::PlayOccupation {
            card_id: id.to_owned(),
        };
        let toad = || (Space::MeetingPlace, play_minor("C078"));
        run_round(
            &mut game,
            [
                if toad_round == 1 {
                    toad()
                } else {
                    (Space::DayLaborer, none())
                },
                (Space::Lessons, occupation("C118")),
                (Space::Fishing, none()),
                (Space::Forest, none()),
            ],
        );
        // Seat 1 now has the wood. Take a second occupation and pay for
        // the cart on an even round; it must not pay a stone on R2 itself.
        run_round(
            &mut game,
            [
                (Space::DayLaborer, none()),
                (Space::Lessons, occupation("C111")),
                (Space::Fishing, none()),
                (Space::MeetingPlace, play_minor("C079")),
            ],
        );
        for round in 3..=14 {
            assert_eq!(game.public.round, round);
            let [first, second] = &game.public.players[..] else {
                unreachable!()
            };
            let reed_due = if round > toad_round {
                &reed_rounds[..]
            } else {
                &[]
            };
            assert_eq!(
                scheduled_rounds(first, "C078"),
                reed_due
                    .iter()
                    .copied()
                    .filter(|&r| r > round)
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                scheduled_rounds(second, "C079"),
                ((round + 1)..=14)
                    .filter(|r| r % 2 == 0)
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                first.supply.reed,
                reed_due.iter().filter(|&&r| r <= round).count() as u32
            );
            assert_eq!(second.supply.stone, u32::from(round / 2 - 1));
            assert_eq!((first.supply.stone, second.supply.reed), (0, 0));
            assert_eq!(second.supply.wood, u32::from(round.min(6)));
            // Reopen immediately before the first reed, then continue from
            // the real save. No worker below takes reed, stone or wood.
            if round + 1 == reed_rounds[0] {
                // The v5 position hash intentionally predates this ledger.
                // Even a consistent snapshot must match the logged owner.
                let mut misplaced = game.clone();
                let next = reed_rounds[0];
                let delivery = misplaced.public.players[0]
                    .round_space_deliveries
                    .remove(&next)
                    .unwrap();
                assert_eq!(delivery.len(), 1);
                assert_eq!(delivery[0].card_id, "C078");
                misplaced.public.players[1]
                    .round_space_deliveries
                    .entry(next)
                    .or_default()
                    .extend(delivery);
                assert_eq!(misplaced.state_hash(), game.state_hash());
                assert_ne!(misplaced.integrity_hash(), game.integrity_hash());
                assert!(Game::load_json(&misplaced.save_json().unwrap())
                    .unwrap_err()
                    .contains("material deliveries"));

                let saved = game.save_json().unwrap();
                game = Game::load_json(&saved).unwrap();
                assert_eq!(game.save_json().unwrap(), saved);
            }
            run_round(
                &mut game,
                [
                    (Space::DayLaborer, none()),
                    (Space::Fishing, none()),
                    (Space::GrainSeeds, none()),
                    if round == toad_round {
                        toad()
                    } else {
                        (Space::ClayPit, none())
                    },
                ],
            );
        }
        assert!(game.public.finished);
        assert!(game
            .public
            .players
            .iter()
            .all(|p| p.round_space_deliveries.is_empty()));
        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            (*game.card_set).clone(),
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, game.public);
        assert_eq!(replay.state_hash(), game.state_hash());
        assert_eq!(replay.integrity_hash(), game.integrity_hash());
        assert_eq!(replay.save_json().unwrap(), game.save_json().unwrap());
    }
}
