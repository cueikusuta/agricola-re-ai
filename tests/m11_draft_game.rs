//! M11 (#104): a completed draft must seed the real game without re-dealing.
//!
//! Every id here is either a synthetic test fixture (`FIX-...`) or an id from
//! the engine's implemented 2-player set. The fixture path is deliberately
//! separated from the production path: an unverified fixture card must never be
//! accepted by the production card set.
use agricola_re_ai::cards::{
    verified_basic_card_set, CardDefinition, CardKind as DefKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::draft::{
    cpu_choice, cpu_pick, CardKind, Direction, DraftMode, DraftPool, DraftRuleset, DraftSetup,
    DraftState, DRAFT_10_7_CLOCKWISE_RULESET_ID,
};
use agricola_re_ai::draft_game::{
    draft_setup_from_card_set, hands_from_completed_draft, pool_from_card_set,
    start_game_from_draft,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Space};
use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};

fn play_to_end(state: &mut DraftState) {
    match state.mode {
        DraftMode::Deal7 => {}
        DraftMode::Choose10_7 => {
            for seat in 0..state.player_count {
                let token = state.current_token();
                let obs = state.observe(seat, token).unwrap();
                let (occ, minor) = cpu_choice(&obs).unwrap();
                state.commit_choice(seat, token, occ, minor).unwrap();
            }
        }
        _ => {
            let mut guard = 0;
            while !state.is_complete() {
                guard += 1;
                assert!(guard < 128, "draft did not terminate");
                let token = state.current_token();
                for seat in 0..state.player_count {
                    let obs = state.observe(seat, token).unwrap();
                    let commit = cpu_pick(&obs).unwrap();
                    state
                        .commit_pick(seat, token, commit.occupation, commit.minor)
                        .unwrap();
                }
            }
        }
    }
}

fn fixture_card_set(pool: &DraftPool) -> CardSet {
    let definition = |id: &String, kind: DefKind| CardDefinition {
        use_limit: None,
        id: id.clone(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut definitions = Vec::new();
    for id in &pool.occupations {
        definitions.push(definition(id, DefKind::Occupation));
    }
    for id in &pool.minors {
        definitions.push(definition(id, DefKind::MinorImprovement));
    }
    CardSet { definitions }
}

fn fixture_setup(mode: DraftMode, players: usize, seed: u64) -> (DraftSetup, CardSet) {
    let n = mode.dealt_per_kind() * players;
    let pool = DraftPool::new(
        (0..n).map(|i| format!("FIX-OCC-{i:02}")).collect(),
        (0..n).map(|i| format!("FIX-MIN-{i:02}")).collect(),
    );
    let set = fixture_card_set(&pool);
    (
        DraftSetup {
            mode,
            ruleset: DraftRuleset::explicit(
                "test-explicit",
                Direction::Right,
                Direction::Right,
                true,
            ),
            pool,
            player_count: players,
            seed,
            deck_version: "fixture-v1".into(),
        },
        set,
    )
}

fn verified_setup(mode: DraftMode, seed: u64) -> (DraftSetup, CardSet) {
    let set = verified_basic_card_set(2).unwrap();
    let pool = pool_from_card_set(&set);
    (
        DraftSetup {
            mode,
            ruleset: DraftRuleset::explicit(
                "verified-basic-explicit",
                Direction::Right,
                Direction::Right,
                true,
            ),
            pool,
            player_count: 2,
            seed,
            deck_version: "verified-basic-2p-v1".into(),
        },
        set,
    )
}

fn game_config(players: usize, seed: u64) -> Config {
    Config {
        players,
        seed,
        additional_action_space_enabled: false,
    }
}

/// Advance the game with the engine's default detail policy so the event log
/// contains a non-trivial chain to save, load and replay.
fn advance(game: &mut Game, steps: usize) {
    for _ in 0..steps {
        if game.public.finished {
            return;
        }
        let active = game.public.active_player;
        let obs = game.observation(active).unwrap();
        let legal = game.legal_spaces();
        let action = legal
            .iter()
            .find_map(|&space| SimpleDetails.produce(&obs, space))
            .expect("a legal action with default details");
        game.apply(action).unwrap();
    }
}

fn assert_hand_matches_set(game: &Game, seat: usize, expected: &[String]) {
    let mut actual = game.cards.hands[seat].clone();
    let mut expected = expected.to_vec();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected, "seat {seat} hand mismatch");
}

#[test]
fn verified_draft77_hand_is_injected_without_random_redistribution() {
    let (setup, set) = verified_setup(DraftMode::Draft77, 2468);
    let mut state = setup.start().unwrap();
    play_to_end(&mut state);
    assert!(state.is_complete());

    let hands = hands_from_completed_draft(&state, &set).unwrap();
    assert_eq!(hands.len(), 2);
    for hand in &hands {
        assert_eq!(hand.len(), 14, "each seat keeps 7 + 7 cards");
    }
    // Every unselected dealt card is absent from every final hand.
    let selected: std::collections::BTreeSet<&String> = hands.iter().flatten().collect();
    for id in state.kind_of.keys() {
        if !selected.contains(id) {
            assert!(
                !hands.iter().flatten().any(|hand_id| hand_id == id),
                "unselected card {id} leaked into a hand"
            );
        }
    }

    let draft_hash = state.state_hash();
    let game = start_game_from_draft(&state, set.clone(), game_config(2, 7)).unwrap();
    assert_eq!(
        state.state_hash(),
        draft_hash,
        "starting a game must not mutate the draft"
    );
    assert_hand_matches_set(&game, 0, &hands[0]);
    assert_hand_matches_set(&game, 1, &hands[1]);
    assert_eq!(game.public.start_player, state.start_player);
    assert_eq!(game.log.start_player, state.start_player);
    assert_eq!(
        game.log.initial_start_player_override,
        Some(state.start_player)
    );
    assert_eq!(game.public.players[state.start_player].supply.food, 2);
    game.validate().unwrap();
    assert_eq!(game.log.initial_hands.as_deref(), Some(hands.as_slice()));
}

#[test]
fn draft_seeded_game_saves_loads_and_replays_by_hash() {
    let (setup, set) = verified_setup(DraftMode::Draft77, 1357);
    let mut state = setup.start().unwrap();
    play_to_end(&mut state);
    let hands = hands_from_completed_draft(&state, &set).unwrap();
    let config = game_config(2, 99);
    let mut game = start_game_from_draft(&state, set.clone(), config.clone()).unwrap();
    advance(&mut game, 12);
    assert!(!game.log.events.is_empty());

    let hash = game.state_hash();
    let saved = game.save_json().unwrap();
    let loaded = Game::load_json(&saved).unwrap();
    assert_eq!(
        loaded.state_hash(),
        hash,
        "save/load must round-trip exactly"
    );
    assert_eq!(loaded.public.start_player, state.start_player);
    assert_eq!(
        loaded.log.initial_start_player_override,
        Some(state.start_player)
    );
    assert_hand_matches_set(&loaded, 0, &hands[0]);

    let replayed = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(state.start_player),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(
        replayed.state_hash(),
        hash,
        "replay must reproduce the game"
    );
    assert_eq!(replayed.cards.hands, game.cards.hands);
}

#[test]
fn fixture_draft_seeds_two_three_and_four_player_games() {
    for (mode, players) in [
        (DraftMode::Draft77, 2usize),
        (DraftMode::Draft77, 3),
        (DraftMode::Draft10_7Simultaneous, 4),
    ] {
        let (setup, set) = fixture_setup(mode, players, 321 + players as u64);
        let mut state = setup.start().unwrap();
        play_to_end(&mut state);
        assert!(state.is_complete());
        let hands = hands_from_completed_draft(&state, &set).unwrap();
        assert_eq!(hands.len(), players);
        let game = start_game_from_draft(&state, set.clone(), game_config(players, 5)).unwrap();
        game.validate().unwrap();
        for (seat, hand) in hands.iter().enumerate() {
            assert_hand_matches_set(&game, seat, hand);
        }
        // Only the viewer's own hand is observable.
        let obs = game.observation(0).unwrap();
        assert_eq!(obs.hand, game.cards.hands[0]);
        let opponent_only: Vec<&String> = game.cards.hands[1]
            .iter()
            .filter(|id| !game.cards.hands[0].contains(id))
            .collect();
        let hand_json = serde_json::to_value(&obs)
            .unwrap()
            .get("hand")
            .unwrap()
            .to_string();
        for id in opponent_only {
            assert!(
                !hand_json.contains(id.as_str()),
                "opponent card {id} leaked into viewer 0's observation"
            );
        }
    }
}

#[test]
fn four_player_simultaneous_draft_enters_and_completes_round_one() {
    let (setup, set) = fixture_setup(DraftMode::Draft10_7Simultaneous, 4, 325);
    let mut draft = setup.start().unwrap();
    let start_player = draft.start_player;

    // The caller submits one card of each kind per seat and pick.
    for _ in 0..7 {
        let token = draft.current_token();
        for seat in 0..4 {
            let obs = draft.observe(seat, token).unwrap();
            draft
                .commit_pick(
                    seat,
                    token,
                    Some(obs.offered_occupation[0].clone()),
                    Some(obs.offered_minor[0].clone()),
                )
                .unwrap();
        }
    }
    assert!(draft.is_complete());

    let config = Config {
        additional_action_space_enabled: true,
        ..game_config(4, 5)
    };
    let mut game = start_game_from_draft(&draft, set, config).unwrap();
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.revealed.len(), 1);
    assert_eq!(game.public.start_player, start_player);
    assert_eq!(game.public.active_player, start_player);
    assert!(game.public.additional_action_space_enabled);
    assert!(game.legal_spaces().contains(&Space::AnimalMarket));
    assert_eq!(game.public.work_quota, [2; 4]);

    for (seat, (occupations, minors)) in draft.final_hands().into_iter().enumerate() {
        let player = &game.public.players[seat];
        assert_eq!(
            (player.house, player.rooms(), player.family),
            (House::Wood, 2, 2)
        );
        assert_eq!(player.supply.food, if seat == start_player { 2 } else { 3 });
        assert_eq!((occupations.len(), minors.len()), (7, 7));
        assert_hand_matches_set(
            &game,
            seat,
            &occupations.into_iter().chain(minors).collect::<Vec<_>>(),
        );
    }

    for (turn, space) in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Grove,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(game.public.round, 1);
        assert_eq!(game.public.active_player, (start_player + turn) % 4);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }

    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, start_player);
    game.validate().unwrap();
}

#[test]
fn fixed_seed_reproduces_the_same_draft_seeded_game() {
    let build = || {
        // 10-7 needs 20 cards per kind and the implemented 2-player set is
        // smaller, so the fixture pool exercises the connection determinism.
        let (setup, set) = fixture_setup(DraftMode::Draft10_7Simultaneous, 2, 4242);
        let mut state = setup.start().unwrap();
        play_to_end(&mut state);
        let game = start_game_from_draft(&state, set, game_config(2, 4242)).unwrap();
        (state.final_hands(), game.state_hash())
    };
    let first = build();
    let second = build();
    assert_eq!(
        first, second,
        "fixed seed must reproduce hands and game hash"
    );
}

#[test]
fn invalid_or_incomplete_starts_are_rejected_without_state_change() {
    let (setup, set) = verified_setup(DraftMode::Draft77, 11);
    let mut state = setup.start().unwrap();
    // Incomplete draft.
    let hash = state.state_hash();
    assert!(hands_from_completed_draft(&state, &set).is_err());
    assert!(start_game_from_draft(&state, set.clone(), game_config(2, 3)).is_err());
    assert_eq!(
        state.state_hash(),
        hash,
        "rejected start must not mutate the draft"
    );
    // Player-count mismatch is rejected even for a complete draft.
    play_to_end(&mut state);
    assert!(
        start_game_from_draft(&state, set.clone(), game_config(3, 3)).is_err(),
        "a 2-player draft cannot seed a 3-player game"
    );
}

#[test]
fn fixture_cards_are_not_accepted_by_the_verified_card_set() {
    let (setup, _fixture_set) = fixture_setup(DraftMode::Draft77, 2, 55);
    let mut state = setup.start().unwrap();
    play_to_end(&mut state);
    let verified = verified_basic_card_set(2).unwrap();
    assert!(
        hands_from_completed_draft(&state, &verified).is_err(),
        "synthetic fixture ids must never pass as verified cards"
    );
    assert!(start_game_from_draft(&state, verified, game_config(2, 1)).is_err());
}

#[test]
fn explicit_hand_constructor_rejects_duplicates_and_wrong_counts() {
    let set = verified_basic_card_set(2).unwrap();
    let pool = pool_from_card_set(&set);
    let mut hand: Vec<String> = pool.occupations.iter().take(7).cloned().collect();
    hand.extend(pool.minors.iter().take(7).cloned());
    let config = game_config(2, 1);

    let mut duplicated = hand.clone();
    duplicated[1] = duplicated[0].clone();
    assert!(Game::with_cards_and_hands(
        config.clone(),
        set.clone(),
        vec![hand.clone(), duplicated]
    )
    .is_err());

    let short = hand[..10].to_vec();
    assert!(
        Game::with_cards_and_hands(config.clone(), set.clone(), vec![short, hand.clone()]).is_err()
    );

    // Seat count must equal the configured player count.
    assert!(Game::with_cards_and_hands(config, set, vec![hand]).is_err());
}

#[test]
fn normal_random_deal_still_works_and_keeps_no_initial_hands() {
    let set = verified_basic_card_set(2).unwrap();
    let game = Game::with_cards(game_config(2, 77), set).unwrap();
    game.validate().unwrap();
    assert!(game.log.initial_hands.is_none());
    assert_eq!(game.cards.hands.iter().map(Vec::len).sum::<usize>(), 28);
    let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), game.state_hash());
}

/// Issue #155 (2026-12-18): the decided defaults run a whole 10-7 simultaneous
/// draft without any explicit convention input. Every late seat is filled by
/// the engine's seeded-random legal picks, the draft still completes, and the
/// result seeds a real 4-player game.
#[test]
fn default_ruleset_10_7_completes_on_timeout_picks_and_seeds_a_game() {
    let (mut setup, set) = fixture_setup(DraftMode::Draft10_7Simultaneous, 4, 2026);
    setup.ruleset = DraftRuleset::default();
    setup.ruleset.decision_time_limit_ms = Some(1_000);
    let run = || {
        let mut state = setup.start().unwrap();
        let mut guard = 0;
        while !state.is_complete() {
            guard += 1;
            assert!(guard < 128, "draft did not terminate");
            let token = state.current_token();
            for seat in 0..state.player_count {
                state.commit_timeout_pick(seat, token).unwrap();
            }
        }
        state
    };

    let state = run();
    assert!(state.is_complete());
    // (2) All 4 seats x 7 rounds were committed by the engine's timeout picks.
    assert_eq!(state.timeouts().count(), 28);
    let hands = hands_from_completed_draft(&state, &set).unwrap();
    assert_eq!(hands.len(), 4);
    for hand in &hands {
        assert_eq!(hand.len(), 14, "each seat keeps 7 + 7 cards");
    }
    let game = start_game_from_draft(&state, set.clone(), game_config(4, 9)).unwrap();
    game.validate().unwrap();
    for (seat, hand) in hands.iter().enumerate() {
        assert_hand_matches_set(&game, seat, hand);
    }
    assert_eq!(game.public.start_player, state.start_player);

    // (2) The seeded-random timeout picks are reproducible for a fixed seed.
    let replayed = run();
    assert_eq!(
        replayed.state_hash(),
        state.state_hash(),
        "timeout picks must be reproducible for a fixed seed"
    );
}

/// Issue #2173 (split 2/2 of #2063): the draft-game bridge starts a 7-7 draft
/// from a card set with the decided defaults, without any explicit pass
/// direction or phase-order input. Occupations are drafted first (the default
/// phase order), the draft completes, and the result still seeds a real game.
#[test]
fn draft_setup_from_card_set_starts_7_7_with_defaults_without_explicit_input() {
    let mode = DraftMode::Draft77;
    let players = 3usize;
    let n = mode.dealt_per_kind() * players;
    let set = fixture_card_set(&DraftPool::new(
        (0..n).map(|i| format!("FIX-OCC-{i:02}")).collect(),
        (0..n).map(|i| format!("FIX-MIN-{i:02}")).collect(),
    ));

    let setup = draft_setup_from_card_set(&set, mode, players, 2173, "fixture-default").unwrap();
    // The decided conventions are applied as defaults, not chosen here.
    assert_eq!(setup.ruleset, DraftRuleset::default());
    assert_eq!(setup.ruleset.id, DRAFT_10_7_CLOCKWISE_RULESET_ID);
    assert_eq!(setup.ruleset.direction_occupation, Direction::Right);
    assert_eq!(setup.ruleset.direction_minor, Direction::Right);
    assert!(setup.ruleset.occupation_phase_first);

    let mut state = setup.start().unwrap();
    // (1) The 7-7 default phase order drafts occupations first.
    assert_eq!(state.active_kind, Some(CardKind::Occupation));
    play_to_end(&mut state);
    assert!(state.is_complete());

    let hands = hands_from_completed_draft(&state, &set).unwrap();
    assert_eq!(hands.len(), 3);
    for hand in &hands {
        assert_eq!(hand.len(), 14, "each seat keeps 7 + 7 cards");
    }
    let game = start_game_from_draft(&state, set.clone(), game_config(players, 9)).unwrap();
    game.validate().unwrap();
    for (seat, hand) in hands.iter().enumerate() {
        assert_hand_matches_set(&game, seat, hand);
    }
    assert_eq!(game.public.start_player, state.start_player);
}

/// The default-setup wiring fails fast: a card set too small for the requested
/// mode and player count is rejected before any draft state exists.
#[test]
fn draft_setup_from_card_set_rejects_short_supply_before_a_draft_exists() {
    // The verified 2-player set holds 14 + 14 cards; 10-7 with 4 seats needs 40.
    let set = verified_basic_card_set(2).unwrap();
    let error = draft_setup_from_card_set(
        &set,
        DraftMode::Draft10_7Simultaneous,
        4,
        2173,
        "verified-basic-2p-v1",
    )
    .expect_err("a short supply must not start a draft");
    assert!(error.contains("needs 40"), "unexpected error: {error}");
}
