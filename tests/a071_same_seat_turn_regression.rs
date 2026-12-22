//! Verification-only regression after #2822. No runtime code or card rules change.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
use agricola_re_ai::model::{Config, Game, Space};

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

fn start_game() -> Game {
    let set = card_set_for_game(2, true);
    assert!(set.definition("B080").is_some());
    let mut hands = vec![vec!["B080".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B080");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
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

#[test]
fn a071_window_b080_stays_legal_before_a_fresh_same_seat_placement() {
    let mut game = start_game();
    for _ in 1..=2 {
        place(&mut game, 1, Space::Fishing);
        place(&mut game, 0, Space::Forest);
        place(&mut game, 1, Space::DayLaborer);
        place(&mut game, 0, Space::ReedBank);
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
        let space = if seat == 0
            && birth_round.is_none()
            && legal.contains(&Space::FamilyGrowthWithRoom)
        {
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
    let exchange = FreeAction::CardAnytime {
        card_id: "B080".to_owned(),
        effect_index: 0,
        payload: AnytimePayload::RateMix(vec![(0, 1)]),
    };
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
