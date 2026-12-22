//! A fresh same-seat rotation and an explicitly retained turn are distinct.
use agricola_re_ai::cards::{card_set_for_game, CardEffect, CardKind, CardRequirement};
use agricola_re_ai::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat);
    assert!(
        game.legal_spaces().contains(&space),
        "seat {seat}: {space:?}"
    );
    game.apply(Action { space, detail })
        .expect("legal fixture move");
}

fn place(game: &mut Game, seat: usize, space: Space) {
    work(game, seat, space, Detail::None);
}

fn start_game(include_b094: bool, without_position_prereqs: bool) -> Game {
    let mut set = card_set_for_game(2, true);
    if without_position_prereqs {
        // In this valid custom set, legacy saves need not carry the position
        // ledger. Keep the real B094 and B080 definitions unchanged.
        set.definitions.retain(|card| {
            !card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::Prerequisite {
                        rule: CardRequirement::WorkerOnSpace(_),
                    }
                )
            })
        });
    }
    assert!(set.definition("B080").is_some());
    let mut hands = vec![vec!["B080".to_owned()], vec![]];
    if include_b094 {
        assert!(set.definition("B094").is_some());
        hands[0].push("B094".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| {
                card.kind == kind && card.id != "B080" && (!include_b094 || card.id != "B094")
            });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = seat == 0 && (kind == CardKind::MinorImprovement || include_b094);
            let count = if reserved { 6 } else { 7 };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 80,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        1,
    )
    .expect("valid ordinary deal")
}

fn first_round_with_extra_worker(include_b094: bool, without_position_prereqs: bool) -> Game {
    let mut game = start_game(include_b094, without_position_prereqs);
    for round in 1..=2 {
        place(&mut game, 1, Space::Fishing);
        place(&mut game, 0, Space::Forest);
        place(&mut game, 1, Space::DayLaborer);
        if include_b094 && round == 1 {
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "B094".to_owned(),
                },
            );
        } else {
            place(&mut game, 0, Space::ReedBank);
        }
    }
    place(&mut game, 1, Space::Fishing);
    work(
        &mut game,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![10],
            stables: vec![],
        },
    );
    place(&mut game, 1, Space::DayLaborer);
    place(&mut game, 0, Space::ClayPit);
    place(&mut game, 1, Space::Fishing);
    place(&mut game, 0, Space::ClayPit);
    place(&mut game, 1, Space::DayLaborer);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B080".to_owned(),
        },
    );
    assert_eq!(game.public.round, 5);

    // The room permits ordinary family growth as soon as Stage 2 reveals it.
    // The other player takes Meeting Place to start the following round.
    let mut birth_round = None;
    while game.public.round <= birth_round.unwrap_or(7) {
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let preferred: &[Space] = if seat == 0 {
            &[Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        } else {
            &[Space::MeetingPlace, Space::Forest, Space::ReedBank]
        };
        let space =
            if seat == 0 && birth_round.is_none() && legal.contains(&Space::FamilyGrowthWithRoom) {
                birth_round = Some(game.public.round);
                Space::FamilyGrowthWithRoom
            } else {
                *preferred
                    .iter()
                    .find(|space| legal.contains(space))
                    .expect("legal filler")
            };
        place(&mut game, seat, space);
    }
    assert_eq!(
        game.public.round,
        birth_round.expect("Stage 2 growth card") + 1
    );
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.work_quota, vec![3, 2]);
    game
}

fn b080_exchange() -> FreeAction {
    FreeAction::CardAnytime {
        card_id: "B080".to_owned(),
        effect_index: 0,
        payload: AnytimePayload::RateMix(vec![(0, 1)]),
    }
}

#[test]
fn a071_window_b080_stays_legal_before_a_fresh_same_seat_placement() {
    let mut game = first_round_with_extra_worker(false, false);
    // The last two moves are separate turns for seat 0, not a B094
    // continuation. Seat 1 has simply used both of its people.
    place(&mut game, 1, Space::DayLaborer);
    place(&mut game, 0, Space::ClayPit);
    place(&mut game, 1, Space::Fishing);
    place(&mut game, 0, Space::Forest);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.workers_placed, vec![2, 2]);
    assert!(!game.has_pending());
    let last = game
        .public
        .round_placement_history
        .last_placement_overall()
        .unwrap();
    assert_eq!((last.player, last.space), (0, Space::Forest));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B080"));
    let supply = game.public.players[0].supply.clone();
    assert!(supply.clay >= 2);

    let mut restored = Game::load_json(&game.save_json().unwrap()).expect("ordinary save/replay");
    assert_eq!(restored.state_hash(), game.state_hash());
    let exchange = b080_exchange();
    let window = game.current_action_window(0);
    let restored_window = restored.current_action_window(0);
    let listed = game.legal_anytime_actions(0).contains(&exchange);
    let restored_listed = restored.legal_anytime_actions(0).contains(&exchange);
    let live_result = game.apply_free(0, exchange.clone());
    let restored_result = restored.apply_free(0, exchange);
    assert_eq!(
        (
            window,
            restored_window,
            listed,
            restored_listed,
            live_result,
            restored_result,
        ),
        (
            ActionWindow::OwnTurnBeforeWork,
            ActionWindow::OwnTurnBeforeWork,
            true,
            true,
            Ok(()),
            Ok(()),
        ),
        "B080 must remain usable before a fresh turn even when the active seat did not change"
    );
    assert_eq!(game.public.players[0].supply.clay, supply.clay - 2);
    assert_eq!(game.public.players[0].supply.stone, supply.stone + 1);
    assert_eq!(restored.state_hash(), game.state_hash());
}

fn check_b094_same_seat_after_fencing(check_legacy_history: bool) {
    let mut game = first_round_with_extra_worker(true, check_legacy_history);
    place(&mut game, 1, Space::DayLaborer);
    place(&mut game, 0, Space::Forest);
    place(&mut game, 1, Space::Fishing);
    assert!(game.legal_anytime_actions(0).contains(&b080_exchange()));

    let proposal = game
        .fence_hints()
        .proposals
        .into_iter()
        .find(|p| p.pastures.len() == 1 && p.pastures[0].len() == 1 && p.cost_wood == 4)
        .expect("ordinary new pasture");
    let result = game
        .apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: proposal.pastures,
            },
        })
        .unwrap();
    let Transition::Paused(offer) = result else {
        panic!("B094 should offer to retain the turn");
    };
    assert!(
        matches!(offer.kind, PendingKind::Custom { ref source_card, .. } if source_card == "B094")
    );
    assert_eq!(game.current_action_window(0), ActionWindow::Closed);
    let paused = game.save_json().unwrap();
    for (confirmed, expected_window) in [
        (false, ActionWindow::OwnTurnBeforeWork),
        (true, ActionWindow::OwnTurnAfterWork),
    ] {
        let mut answered = Game::load_json(&paused).unwrap();
        answered
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": confirmed}),
            })
            .unwrap();
        // Neither the active seat, quota nor last placement distinguishes the
        // two branches: seat 1 was already out of available people.
        assert_eq!(answered.public.active_player, 0);
        assert_eq!(answered.public.workers_placed, vec![2, 2]);
        assert_eq!(answered.public.work_quota, vec![3, 2]);
        assert_eq!(
            answered.public.round_placement_history.last_space_by(0),
            Some(Space::Fencing)
        );
        assert_eq!(answered.current_action_window(0), expected_window);
        assert_eq!(
            answered.search_clone().current_action_window(0),
            expected_window
        );
        let save = answered.save_json().unwrap();
        let mut restored = Game::load_json(&save).unwrap();
        assert_eq!(restored.current_action_window(0), expected_window);
        let exchange = b080_exchange();
        if check_legacy_history {
            let mut legacy: serde_json::Value = serde_json::from_str(&save).unwrap();
            assert!(legacy["public"]
                .as_object_mut()
                .unwrap()
                .remove("round_placement_history")
                .is_some());
            let legacy = Game::load_json(&legacy.to_string()).unwrap();
            assert!(legacy
                .public
                .round_placement_history
                .last_placement_overall()
                .is_none());
            assert_eq!(legacy.current_action_window(0), expected_window);
            assert_eq!(
                legacy.legal_anytime_actions(0).contains(&exchange),
                !confirmed
            );
        }
        assert_eq!(
            restored.legal_anytime_actions(0).contains(&exchange),
            !confirmed
        );
        assert_eq!(restored.apply_free(0, exchange).is_ok(), !confirmed);

        // A subsequent ordinary work action consumes the retained turn.
        place(&mut restored, 0, Space::ClayPit);
        assert_eq!(restored.public.round, game.public.round + 1);
        assert_eq!(
            restored.current_action_window(restored.public.active_player),
            ActionWindow::OwnTurnBeforeWork
        );
    }
}

#[test]
fn b094_accept_and_decline_distinguish_the_same_seat_after_fencing() {
    check_b094_same_seat_after_fencing(false);
}

#[test]
fn b094_replay_recovers_the_retained_seat_without_saved_placement_history() {
    check_b094_same_seat_after_fencing(true);
}
