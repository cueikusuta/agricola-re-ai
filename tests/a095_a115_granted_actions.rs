//! Scenario tests for A095 釣り師 (Angler) and A115 森林官 (Chief Forester).
//!
//! These tests exercise the real work-action dispatcher, the pre-action
//! accumulation snapshot, typed pending resolution, granted-action storage,
//! free-action execution, and save/load. A149/B131 are intentionally absent:
//! open PR #599 owns their spec/test corrections.

use agricola_re_ai::cards::{
    CardDefinition, CardEffect, CardKind, CardSet, ChoiceGainOption, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, FreeAction, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, Improvement, Space, Tile};
use agricola_re_ai::pending::{ImprovementPlayTarget, PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};

fn filler(kind: CardKind, index: usize) -> CardDefinition {
    let prefix = match kind {
        CardKind::Occupation => "OCC",
        CardKind::MinorImprovement => "MIN",
    };
    CardDefinition {
        use_limit: None,
        id: format!("FILLER_{prefix}_{index}"),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn test_card_set(players: usize) -> CardSet {
    let registry = build_default_registry().expect("default registry builds");
    let pool = CardPool::new(&registry, players, true);
    let mut set = card_set_from_pool(&registry, &pool);
    for id in ["A095", "A115"] {
        assert!(
            set.definitions.iter().any(|card| card.id == id),
            "{id} must be registered"
        );
    }
    // Deterministic free minors used to prove A095 can play from hand when no
    // major improvement is affordable, including a card with an on-play choice.
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "FILLER_A095_MINOR".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    });
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "FILLER_A095_CHOICE".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayChoiceGain {
            options: vec![
                ChoiceGainOption {
                    good: Good::Food,
                    amount: 2,
                    per_animal: None,
                },
                ChoiceGainOption {
                    good: Good::Food,
                    amount: 5,
                    per_animal: None,
                },
            ],
        }],
        post_play: PostPlayDestination::PlayedArea,
    });
    for index in 0..5 {
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: format!("FILLER_INERT_OCC_{index}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let min_per_kind = 7 * players;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind)
            .count();
        for index in count..min_per_kind {
            set.definitions.push(filler(kind, index));
        }
    }
    set.validate(players).expect("test card set validates");
    set
}

fn game_with_cards(players: usize) -> Game {
    Game::with_cards(
        Config {
            players,
            seed: 41,
            additional_action_space_enabled: true,
        },
        test_card_set(players),
    )
    .expect("game creates")
}

fn explicit_hands(
    set: &CardSet,
    players: usize,
    owner_occupation: &str,
    owner_minors: &[&str],
) -> Vec<Vec<String>> {
    let mut hands = vec![Vec::new(); players];
    let mut used = std::collections::BTreeSet::new();
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut counts = vec![0usize; players];
        let requested: Vec<String> = if kind == CardKind::Occupation {
            vec![owner_occupation.to_owned()]
        } else {
            owner_minors.iter().map(|id| (*id).to_owned()).collect()
        };
        assert!(requested.len() <= 7);
        for id in requested {
            let card = set.definition(&id).expect("requested card exists");
            assert_eq!(card.kind, kind);
            assert!(used.insert(id.clone()), "duplicate requested card {id}");
            hands[0].push(id);
            counts[0] += 1;
        }
        let remaining: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !used.contains(&card.id))
            .map(|card| card.id.clone())
            .collect();
        let mut remaining = remaining.into_iter();
        for seat in 0..players {
            while counts[seat] < 7 {
                let id = remaining
                    .next()
                    .unwrap_or_else(|| panic!("not enough {kind:?} cards for {players} players"));
                assert!(used.insert(id.clone()), "duplicate fixture card {id}");
                hands[seat].push(id);
                counts[seat] += 1;
            }
        }
    }
    hands
}

fn take_card_from_state(game: &mut Game, card_id: &str) {
    for hand in &mut game.cards.hands {
        if let Some(index) = hand.iter().position(|id| id == card_id) {
            hand.remove(index);
            return;
        }
    }
    if let Some(index) = game.cards.undealt.iter().position(|id| id == card_id) {
        game.cards.undealt.remove(index);
        return;
    }
    panic!("{card_id} must exist in the card state");
}

fn move_card_to_played(game: &mut Game, player: usize, card_id: &str) {
    take_card_from_state(game, card_id);
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
    let points = game
        .card_set
        .definition(card_id)
        .map(|card| card.points)
        .unwrap_or(0);
    agricola_re_ai::cards::update_card_points_on_play(&mut game.public.players[player], points)
        .expect("card points update");
}

fn move_card_to_hand(game: &mut Game, player: usize, card_id: &str) {
    if game.cards.hands[player].iter().any(|id| id == card_id) {
        return;
    }
    take_card_from_state(game, card_id);
    game.cards.hands[player].push(card_id.to_string());
}

fn setup_with_card(card_id: &str) -> (Game, usize) {
    setup_with_card_for_players(card_id, 2)
}

fn setup_with_card_for_players(card_id: &str, players: usize) -> (Game, usize) {
    let mut game = game_with_cards(players);
    let owner = game.public.active_player;
    move_card_to_played(&mut game, owner, card_id);
    (game, owner)
}

fn improvement_option_index(game: &Game, major: bool) -> usize {
    improvement_option_index_for(game, major, None)
}

fn improvement_option_index_for(game: &Game, major: bool, minor_id: Option<&str>) -> usize {
    let pending = game
        .pending()
        .expect("A095 must pause for its improvement play");
    match &pending.kind {
        PendingKind::AfterWorkerSpaceImprovementPlay { options, .. } => options
            .iter()
            .position(|option| match (&option.target, major) {
                (ImprovementPlayTarget::Major { .. }, true) => true,
                (ImprovementPlayTarget::Minor { card_id, .. }, false) => {
                    minor_id.is_none_or(|expected| card_id == expected)
                }
                _ => false,
            })
            .unwrap_or_else(|| panic!("expected {} option", if major { "major" } else { "minor" })),
        other => panic!("expected A095 improvement-play pending, got {other:?}"),
    }
}

fn granted_one_field_sow_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .granted_actions
        .iter()
        .filter(|grant| grant.kind == "sow_one_field" && grant.source_card == "A115")
        .count()
}

#[test]
fn a095_registered_on_worker_placed_event() {
    let registry = build_default_registry().expect("default registry builds");
    let candidates = registry.event_candidates(agricola_re_ai::registry::EventKind::WorkerPlaced);
    for id in ["A095", "A115"] {
        let card_id = registry.card_id(id).expect("card id");
        assert!(candidates.contains(&card_id), "{id} must be indexed");
    }
}

#[test]
fn a095_fishing_at_most_two_grants_and_resolves_major_improvement() {
    for accumulation in [0, 1, 2] {
        let (mut game, owner) = setup_with_card("A095");
        game.public.players[owner].supply.clay = 10;
        game.public.players[owner].supply.wood = 10;
        game.public.players[owner].supply.reed = 10;
        game.public.players[owner].supply.stone = 10;
        game.public
            .accumulations
            .insert(Space::Fishing, accumulation);
        let improvements_before = game.public.players[owner].improvements.len();
        let market_before = game.public.improvement_market.len();

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("Fishing applies");
        assert!(matches!(transition, Transition::Paused(_)));
        let option = improvement_option_index(&game, true);
        let transition = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerSpaceImprovementPlay {
                option_index: option,
            })
            .expect("major improvement resolves");
        assert_eq!(transition, Transition::Completed);

        assert!(game.pending.is_none());
        assert_eq!(
            game.public.players[owner].improvements.len(),
            improvements_before + 1,
            "A095 must play the selected major improvement"
        );
        assert_eq!(game.public.improvement_market.len(), market_before - 1);
    }
}

#[test]
fn a095_major_improvement_supports_fireplace_exchange() {
    let (mut game, owner) = setup_with_card("A095");
    let opponent = 1 - owner;
    let minors: Vec<_> = game.cards.hands[owner]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|card| card.kind == CardKind::MinorImprovement)
        })
        .cloned()
        .collect();
    for id in minors {
        take_card_from_state(&mut game, &id);
        game.cards.hands[opponent].push(id);
    }
    game.public.players[owner]
        .improvements
        .push(Improvement::Fireplace2);
    game.public.improvement_market = vec![Improvement::Hearth4];
    game.public.players[owner].supply.clay = 0;
    game.public.accumulations.insert(Space::Fishing, 0);

    game.apply_with_decisions(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("Fishing applies");
    let option = improvement_option_index(&game, true);
    let PendingKind::AfterWorkerSpaceImprovementPlay { options, .. } =
        game.pending().expect("A095 decision").kind.clone()
    else {
        panic!("expected A095 decision");
    };
    assert!(
        options[option].cost.is_empty(),
        "a Fireplace exchange must not be offered as a resource payment"
    );
    game.resolve_pending_and_resume(PendingResolution::AfterWorkerSpaceImprovementPlay {
        option_index: option,
    })
    .expect("Fireplace exchange resolves");

    assert!(game.public.players[owner]
        .improvements
        .contains(&Improvement::Hearth4));
    assert!(!game.public.players[owner]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert_eq!(
        game.public.improvement_market,
        vec![Improvement::Fireplace2]
    );
    assert_eq!(game.public.players[owner].supply.clay, 0);
}

#[test]
fn a095_one_shot_apply_uses_legal_default_and_completes() {
    let (mut game, owner) = setup_with_card("A095");
    game.public.players[owner].supply.clay = 10;
    game.public.players[owner].supply.wood = 10;
    game.public.players[owner].supply.reed = 10;
    game.public.players[owner].supply.stone = 10;
    game.public.accumulations.insert(Space::Fishing, 2);
    let improvements_before = game.public.players[owner].improvements.len();

    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("one-shot apply resolves A095 with its legal default");
    assert!(game.pending.is_none());
    assert_eq!(
        game.public.players[owner].improvements.len(),
        improvements_before + 1
    );
}

#[test]
fn a095_fishing_three_or_more_does_not_grant() {
    for accumulation in [3, 4] {
        let (mut game, owner) = setup_with_card("A095");
        game.public.players[owner].supply.clay = 10;
        game.public.players[owner].supply.wood = 10;
        game.public.players[owner].supply.reed = 10;
        game.public.players[owner].supply.stone = 10;
        game.public
            .accumulations
            .insert(Space::Fishing, accumulation);
        let improvements_before = game.public.players[owner].improvements.len();

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("Fishing applies");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending.is_none());
        assert_eq!(
            game.public.players[owner].improvements.len(),
            improvements_before
        );
    }
}

#[test]
fn a095_non_fishing_space_does_not_grant() {
    let (mut game, owner) = setup_with_card("A095");
    game.public.players[owner].supply.clay = 10;
    game.public.players[owner].supply.stone = 10;
    game.public.accumulations.insert(Space::Forest, 2);
    let improvements_before = game.public.players[owner].improvements.len();

    let transition = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest applies");
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
    assert_eq!(
        game.public.players[owner].improvements.len(),
        improvements_before
    );
}

#[test]
fn a095_can_play_affordable_minor_from_hand() {
    let (mut game, owner) = setup_with_card("A095");
    move_card_to_hand(&mut game, owner, "FILLER_A095_MINOR");
    game.public.players[owner].supply.food = 0;
    game.public.accumulations.insert(Space::Fishing, 2);

    let transition = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("Fishing applies");
    assert!(matches!(transition, Transition::Paused(_)));
    let option = improvement_option_index_for(&game, false, Some("FILLER_A095_MINOR"));
    let transition = game
        .resolve_pending_and_resume(PendingResolution::AfterWorkerSpaceImprovementPlay {
            option_index: option,
        })
        .expect("minor improvement resolves");
    assert_eq!(transition, Transition::Completed);

    assert!(game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == "FILLER_A095_MINOR"));
    assert_eq!(
        game.public.players[owner].supply.food, 3,
        "2 Fishing food plus the minor improvement's 1-food on-play gain"
    );
}

#[test]
fn a095_choice_minor_is_offered_once_per_choice_and_resolves_selected_gain() {
    let (mut game, owner) = setup_with_card("A095");
    move_card_to_hand(&mut game, owner, "FILLER_A095_CHOICE");
    game.public.players[owner].supply.food = 0;
    game.public.accumulations.insert(Space::Fishing, 2);
    game.apply_with_decisions(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("Fishing applies");
    let PendingKind::AfterWorkerSpaceImprovementPlay { options, .. } =
        game.pending().expect("A095 decision").kind.clone()
    else {
        panic!("expected A095 decision");
    };
    let choice_options: Vec<_> = options
        .iter()
        .enumerate()
        .filter(|(_, option)| {
            matches!(
                &option.target,
                ImprovementPlayTarget::Minor { card_id, choice: Some(_) }
                    if card_id == "FILLER_A095_CHOICE"
            )
        })
        .map(|(index, _)| index)
        .collect();
    assert_eq!(choice_options.len(), 2, "both printed choices must be offered");
    game.resolve_pending_and_resume(PendingResolution::AfterWorkerSpaceImprovementPlay {
        option_index: choice_options[1],
    })
    .expect("selected on-play choice resolves");
    assert_eq!(game.public.players[owner].supply.food, 7);
    assert!(game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == "FILLER_A095_CHOICE"));
}

#[test]
fn a095_does_not_bypass_c032_any_player_gate() {
    let (mut game, owner) = setup_with_card("A095");
    let opponent = 1 - owner;
    for _ in 0..5 {
        let id = (0..5)
            .map(|index| format!("FILLER_INERT_OCC_{index}"))
            .find(|id| {
                game.cards.hands.iter().flatten().any(|card| card == id)
                    || game.cards.undealt.iter().any(|card| card == id)
            })
            .expect("inert occupation filler");
        move_card_to_played(&mut game, opponent, &id);
    }
    move_card_to_hand(&mut game, owner, "C032");
    game.public.players[owner].supply.clay = 2;
    game.public.accumulations.insert(Space::Fishing, 1);
    game.apply_with_decisions(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("Fishing applies");
    let option = improvement_option_index_for(&game, false, Some("C032"));
    let before = game.state_hash();
    let error = game
        .resolve_pending_and_resume(PendingResolution::AfterWorkerSpaceImprovementPlay {
            option_index: option,
        })
        .expect_err("C032 must remain blocked on the granted path");
    assert!(error.contains("C032"), "unexpected error: {error}");
    assert_eq!(game.state_hash(), before, "rejected resolution is atomic");
    assert!(game.pending.is_some());
    assert_eq!(game.public.players[owner].supply.clay, 2);
    assert!(game.cards.hands[owner].iter().any(|id| id == "C032"));
}

#[test]
fn a095_expires_without_a_pause_when_no_improvement_is_legal() {
    let (mut game, owner) = setup_with_card("A095");
    let opponent = 1 - owner;
    let minors: Vec<_> = game.cards.hands[owner]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|card| card.kind == CardKind::MinorImprovement)
        })
        .cloned()
        .collect();
    for id in minors {
        take_card_from_state(&mut game, &id);
        game.cards.hands[opponent].push(id);
    }
    game.public.players[owner].supply = Default::default();
    game.public.accumulations.insert(Space::Fishing, 1);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("Fishing applies");
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
    assert_eq!(game.public.players[owner].supply.food, 1);
}

#[test]
fn a115_forest_grants_one_field_sow_and_rejects_multi_field() {
    for (players, space) in [
        (2, Space::Forest),
        (2, Space::Copse),
        (3, Space::Grove),
        (4, Space::Copse),
        (4, Space::Grove),
    ] {
        let (mut game, owner) = setup_with_card_for_players("A115", players);
        game.public.players[owner].farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[owner].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[owner].supply.grain = 2;

        let transition = game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .expect("wood accumulation applies");
        assert_eq!(transition, Transition::Completed);
        assert_eq!(granted_one_field_sow_count(&game, owner), 1);

        let grain_before = game.public.players[owner].supply.grain;
        let two_fields = vec![
            Plant {
                cell: 1,
                crop: Crop::Grain,
            },
            Plant {
                cell: 2,
                crop: Crop::Grain,
            },
        ];
        assert!(game
            .apply_free(
                owner,
                FreeAction::SowOneField {
                    plantings: two_fields,
                }
            )
            .is_err());
        assert_eq!(granted_one_field_sow_count(&game, owner), 1);
        assert_eq!(game.public.players[owner].supply.grain, grain_before);

        // The ordinary A073 Sow action must not consume A115's restricted grant.
        game.public.players[owner]
            .granted_actions
            .push(agricola_re_ai::model::GrantedAction {
                kind: "sow".into(),
                source_card: "A073".into(),
            });
        assert_eq!(
            game.public.players[owner].granted_actions.len(),
            2,
            "both unrestricted and restricted grants coexist"
        );
        game.apply_free(
            owner,
            FreeAction::Sow {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                }],
            },
        )
        .expect("ordinary granted sow remains independent");
        assert_eq!(granted_one_field_sow_count(&game, owner), 1);
        assert_eq!(game.public.players[owner].granted_actions.len(), 1);
        game.public.players[owner].farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[owner].supply.grain += 1;

        game.apply_free(
            owner,
            FreeAction::SowOneField {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                }],
            },
        )
        .expect("one-field sow resolves");
        assert_eq!(granted_one_field_sow_count(&game, owner), 0);
        assert_eq!(game.public.players[owner].supply.grain, grain_before - 1);
        assert!(matches!(
            game.public.players[owner].farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }
        ));
        assert!(matches!(
            game.public.players[owner].farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
    }
}

#[test]
fn a115_non_wood_space_does_not_grant() {
    let (mut game, owner) = setup_with_card("A115");
    game.public.players[owner].supply.grain = 1;
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("Fishing applies");
    assert_eq!(transition, Transition::Completed);
    assert_eq!(granted_one_field_sow_count(&game, owner), 0);
}

#[test]
fn a115_grant_is_stored_even_when_sowing_is_not_yet_legal() {
    let (mut game, owner) = setup_with_card("A115");
    for cell in &mut game.public.players[owner].farm {
        cell.tile = Tile::Room;
        cell.stable = false;
    }
    game.public.players[owner].supply.grain = 0;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest applies");
    assert_eq!(granted_one_field_sow_count(&game, owner), 1);
    assert!(game
        .apply_free(
            owner,
            FreeAction::SowOneField {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                }],
            },
        )
        .is_err());
    assert_eq!(granted_one_field_sow_count(&game, owner), 1);
}

#[test]
fn a115_grant_survives_save_load_and_executes() {
    let mut set = test_card_set(2);
    // Setup effects make the field and seed reachable in one recorded Lessons
    // play (two work actions per player per round). The three A115 effects
    // under test remain unchanged and are exercised by the following Forest.
    let a115 = set
        .definitions
        .iter_mut()
        .find(|card| card.id == "A115")
        .expect("A115 definition");
    a115.effects.extend([
        CardEffect::OnPlayPlowField {
            fields: 1,
            adjacent: true,
            vegetable_only: false,
        },
        CardEffect::OnPlayGain {
            good: Good::Grain,
            amount: 1,
        },
    ]);
    let hands = explicit_hands(&set, 2, "A115", &[]);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 41,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("replayable game creates");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A115".into(),
        },
    })
    .expect("A115 plays");
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("opponent passes a worker");
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest applies");
    assert_eq!(granted_one_field_sow_count(&game, 0), 1);

    let saved = game.save_json().expect("save");
    let mut restored = Game::load_json(&saved).expect("load");
    assert_eq!(granted_one_field_sow_count(&restored, 0), 1);
    restored
        .apply_free(
            0,
            FreeAction::SowOneField {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                }],
            },
        )
        .expect("restored grant executes");
    assert_eq!(granted_one_field_sow_count(&restored, 0), 0);

    // The free action must also replay, not merely survive JSON round-trip.
    let saved = restored.save_json().expect("save after free action");
    let reloaded = Game::load_json(&saved).expect("reload after free action");
    assert_eq!(granted_one_field_sow_count(&reloaded, 0), 0);
}

#[test]
fn a095_pending_choice_survives_save_load_and_replays() {
    let set = test_card_set(2);
    let hands = explicit_hands(&set, 2, "A095", &["FILLER_A095_MINOR"]);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 41,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("replayable game creates");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".into(),
        },
    })
    .expect("A095 plays");
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("opponent passes a worker");
    assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&1));
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        }),
        Ok(Transition::Paused(_))
    ));

    let saved = game.save_json().expect("save paused game");
    let mut restored = Game::load_json(&saved).expect("load paused game");
    assert_eq!(restored.pending, game.pending);
    let option = improvement_option_index_for(&restored, false, Some("FILLER_A095_MINOR"));
    restored
        .resolve_pending_and_resume(PendingResolution::AfterWorkerSpaceImprovementPlay {
            option_index: option,
        })
        .expect("restored pending resolves");
    assert_eq!(restored.public.players[0].supply.food, 4);
    assert!(restored.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "FILLER_A095_MINOR"));

    let saved = restored.save_json().expect("save resolved game");
    let replayed = Game::load_json(&saved).expect("replay resolved pending event");
    assert!(replayed.pending.is_none());
    assert!(replayed.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "FILLER_A095_MINOR"));
}
