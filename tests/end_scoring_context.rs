//! Verification contract for Issue #622 (`docs/vocab-design/end-scoring-context.md`).
//! Covers read-only `ScoringInput`, single-source-of-truth hand counts, fail-closed
//! input validation, AI projection hand-length updates, privacy invariance, and
//! legacy `hand_size` JSON load compatibility.

use agricola_re_ai::card_zones::{hand_to_hand, move_card, CardMoveCtx, CardZone};
use agricola_re_ai::cards::{
    new_mechanism_card_definitions, play as play_card, CardDefinition, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::evaluation::action_value_with_details;
use agricola_re_ai::model::{Config, Game, Player, Space};
use agricola_re_ai::policy::DetailPolicy;
use agricola_re_ai::score::{
    score_with_cards, scoring_input_for_game_player, scoring_input_for_observer,
    scoring_inputs_for_game, scoring_inputs_for_observation, standings_for_game,
    standings_with_cards, ScoringInput, ScoringInputError,
};

fn c035_card_set() -> CardSet {
    let mut defs: Vec<CardDefinition> = new_mechanism_card_definitions(2)
        .into_iter()
        .filter(|d| d.id == "C035")
        .collect();
    assert_eq!(defs.len(), 1, "C035 definition must exist");
    for i in 0..20 {
        defs.push(CardDefinition {
            id: format!("DUMMY_OCC_{i:02}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        });
        defs.push(CardDefinition {
            id: format!("DUMMY_MIN_{i:02}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    CardSet { definitions: defs }
}

fn game_with_c035(players: usize) -> Game {
    let config = Config {
        players,
        seed: 77,
        additional_action_space_enabled: false,
    };
    Game::with_cards(config, c035_card_set()).expect("game with C035 card set")
}

#[test]
fn c035_hand_length_boundaries_and_non_owner_isolation() {
    let set = c035_card_set();
    let mut owner = Player::new(0, 0);
    owner.played_cards.push("C035".into());
    owner.card_points = 7;

    for hand_len in [0usize, 3, 7, 14, 15] {
        let scored = score_with_cards(ScoringInput::new(&owner, hand_len), &set);
        assert_eq!(scored.categories["cards"], 7);
        assert_eq!(scored.categories["card_bonus"], -(hand_len as i32));
    }

    let other = Player::new(1, 0);
    let other_scored = score_with_cards(ScoringInput::new(&other, 14), &set);
    assert_eq!(other_scored.categories["card_bonus"], 0);
}

#[test]
fn c035_four_player_standings_and_seat_alignment() {
    let set = c035_card_set();
    let make_seat = |id: usize, bonus: i32, has_c035: bool| {
        let mut p = Player::new(id, 0);
        // Set identical building resources for tiebreak equality.
        p.supply.wood = 2;
        if has_c035 {
            p.played_cards.push("C035".into());
            p.card_points = 7;
            // Offset printed 7 so base total before card_bonus equals requested score.
            p.bonus_points = bonus - 7;
        } else {
            p.bonus_points = bonus;
        }
        p
    };

    // Equalize base score differences: seat 0=+20, seat 1=+17, seat 2=+20 (C035), seat 3=+10.
    let p0 = make_seat(0, 20, false);
    let p1 = make_seat(1, 17, false);
    let p2 = make_seat(2, 20, true);
    let p3 = make_seat(3, 10, false);

    // Seat 2 has 3 cards -> 20 - 3 = 17 (ties seat 1 for rank 2).
    let inputs_3 = [
        ScoringInput::new(&p0, 14),
        ScoringInput::new(&p1, 0),
        ScoringInput::new(&p2, 3),
        ScoringInput::new(&p3, 12),
    ];
    let st3 = standings_with_cards(&inputs_3, &set).unwrap();
    assert_eq!(st3.scores[2].categories["card_bonus"], -3);
    assert_eq!(st3.rank[0], 1);
    assert_eq!(st3.rank[1], 2);
    assert_eq!(st3.rank[2], 2);
    assert_eq!(st3.rank[3], 4);

    // Seat 2 has 7 cards -> 20 - 7 = 13 (rank 3). Varying other seats' hands does not affect seat 2.
    let inputs_7a = [
        ScoringInput::new(&p0, 0),
        ScoringInput::new(&p1, 14),
        ScoringInput::new(&p2, 7),
        ScoringInput::new(&p3, 0),
    ];
    let inputs_7b = [
        ScoringInput::new(&p0, 14),
        ScoringInput::new(&p1, 0),
        ScoringInput::new(&p2, 7),
        ScoringInput::new(&p3, 14),
    ];
    let st7a = standings_with_cards(&inputs_7a, &set).unwrap();
    let st7b = standings_with_cards(&inputs_7b, &set).unwrap();
    assert_eq!(st7a.scores[2].total, st7b.scores[2].total);
    assert_eq!(st7a.scores[2].categories["card_bonus"], -7);
    assert_eq!(st7a.rank[2], 3);
}

#[test]
fn scoring_inputs_fail_closed_on_mismatches() {
    let mut game = game_with_c035(2);

    // Seat count mismatch
    game.cards.hands.pop();
    assert!(matches!(
        scoring_inputs_for_game(&game),
        Err(ScoringInputError::SeatCountMismatch {
            players: 2,
            hand_counts: 1
        })
    ));
    assert!(standings_for_game(&game).is_err());

    // Seat ID mismatch
    let mut game2 = game_with_c035(2);
    game2.public.players[1].id = 0;
    assert!(matches!(
        scoring_inputs_for_game(&game2),
        Err(ScoringInputError::SeatIdMismatch {
            expected: 1,
            actual: 0
        })
    ));

    // Observation mismatches
    let game3 = game_with_c035(2);
    let mut obs = game3.observation(0).unwrap();
    obs.hand_counts[0] = obs.hand.len() + 1;
    assert!(matches!(
        scoring_input_for_observer(&obs),
        Err(ScoringInputError::ObserverHandLenMismatch { .. })
    ));
    assert!(matches!(
        scoring_inputs_for_observation(&obs),
        Err(ScoringInputError::ObserverHandLenMismatch { .. })
    ));

    let mut obs_len = game3.observation(0).unwrap();
    obs_len.hand_counts.pop();
    assert!(matches!(
        scoring_inputs_for_observation(&obs_len),
        Err(ScoringInputError::SeatCountMismatch { .. })
    ));
}

#[test]
fn c035_scores_from_authoritative_hands_across_play_paths_and_legacy_json() {
    let mut game = game_with_c035(2);
    game.cards.hands[0] = vec![
        "C035".into(),
        "DUMMY_OCC_00".into(),
        "DUMMY_OCC_01".into(),
        "DUMMY_OCC_02".into(),
    ];
    game.cards.hands[1] = vec!["DUMMY_OCC_03".into(), "DUMMY_OCC_04".into()];
    game.cards.undealt = game
        .card_set
        .definitions
        .iter()
        .map(|d| d.id.clone())
        .filter(|id| !game.cards.hands[0].contains(id) && !game.cards.hands[1].contains(id))
        .collect();
    game.public.players[0].supply.wood = 2;

    // Play C035 via public `cards::play` (which previously did not update `Player.hand_size`).
    play_card(
        &game.card_set,
        &mut game.cards.hands[0],
        &mut game.public.players[0],
        "C035",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .unwrap();
    assert_eq!(game.cards.hands[0].len(), 3);

    let st = standings_for_game(&game).unwrap();
    assert_eq!(st.scores[0].categories["card_bonus"], -3);
    assert_eq!(st.scores[1].categories["card_bonus"], 0);

    // Verify idempotency: repeated scoring does not mutate state or hash.
    let hash_before = game.state_hash();
    let st2 = standings_for_game(&game).unwrap();
    assert_eq!(st, st2);
    assert_eq!(game.state_hash(), hash_before);

    hand_to_hand(&mut game.cards.hands, 0, 1, "DUMMY_OCC_01").unwrap();
    let st = standings_for_game(&game).unwrap();
    assert_eq!(st.scores[0].categories["card_bonus"], -2);
    assert_eq!(st.scores[1].categories["card_bonus"], 0);
    move_card(
        &mut CardMoveCtx {
            cards: &mut game.cards,
            players: &mut game.public.players,
            improvement_market: &mut game.public.improvement_market,
        },
        "DUMMY_OCC_02",
        CardZone::Hand { player: 0 },
        CardZone::Played { player: 0 },
    )
    .unwrap();
    let mut legacy = serde_json::to_value(game.observation(0).unwrap()).unwrap();
    legacy["public"]["players"][0]["hand_size"] = serde_json::json!(9);
    let obs = serde_json::from_value(legacy).unwrap();
    let inputs = scoring_inputs_for_observation(&obs).unwrap();
    assert_eq!(inputs[0].hand_len(), 1);
    assert_eq!(inputs[1].hand_len(), 3);
    let st = standings_with_cards(&inputs, &game.card_set).unwrap();
    assert_eq!(st.scores[0].categories["card_bonus"], -1);
    assert_eq!(st, standings_for_game(&game).unwrap());
    assert!(!serde_json::to_string(&obs).unwrap().contains("\"hand_size\""));

    // Verify legacy save JSON containing a stale `hand_size` field still loads cleanly,
    // ignores the stale value in favor of `cards.hands`, and drops `hand_size` on re-save.
    let save_game = game_with_c035(2);
    let save_hash = save_game.state_hash();
    let saved = save_game.save_json().unwrap();
    let expected_st = standings_for_game(&save_game).unwrap();
    assert_eq!(saved, save_game.save_json().unwrap());
    assert!(
        !saved.contains("\"hand_size\""),
        "new save JSON must not emit removed hand_size field"
    );
    let mut legacy_val: serde_json::Value = serde_json::from_str(&saved).unwrap();
    legacy_val["public"]["players"][0]["hand_size"] = serde_json::json!(9);
    let legacy_json = serde_json::to_string(&legacy_val).unwrap();
    let restored = Game::load_json(&legacy_json).unwrap();
    assert_eq!(restored.state_hash(), save_hash);
    assert_eq!(
        restored.cards.hands[0].len(),
        save_game.cards.hands[0].len()
    );
    let restored_st = standings_for_game(&restored).unwrap();
    assert_eq!(restored_st, expected_st);
    let resaved = restored.save_json().unwrap();
    assert!(!resaved.contains("\"hand_size\""));
}

#[test]
fn ai_projection_reflects_hand_size_reduction_for_c035_owner() {
    struct PlaySpecificOcc(&'static str);
    impl DetailPolicy for PlaySpecificOcc {
        fn produce(
            &self,
            _obs: &agricola_re_ai::model::Observation,
            space: Space,
        ) -> Option<Action> {
            Some(Action {
                space,
                detail: Detail::PlayOccupation {
                    card_id: self.0.into(),
                },
            })
        }
    }

    let mut game = game_with_c035(2);
    game.public.players[0].played_cards.push("C035".into());
    game.public.players[0].card_points = 7;
    game.cards.hands[0] = vec![
        "DUMMY_OCC_00".into(),
        "DUMMY_OCC_01".into(),
        "DUMMY_OCC_02".into(),
    ];
    game.cards.hands[1] = vec!["DUMMY_OCC_03".into()];

    let obs = game.observation(0).unwrap();
    // Playing a zero-effect, zero-cost occupation reduces hand from 3 -> 2,
    // improving C035 card_bonus from -3 -> -2 (+1 point => +3.0 utility).
    let val = action_value_with_details(&obs, Space::Lessons, &PlaySpecificOcc("DUMMY_OCC_00"))
        .expect("projection succeeds");
    assert!((val - 3.0).abs() < 1e-9, "expected +3.0 utility, got {val}");

    // Privacy invariance: swapping opponent hand IDs while preserving hand_counts
    // must leave standings and observer action valuation unchanged.
    let mut swapped = game.clone();
    swapped.cards.hands[1] = vec!["DUMMY_OCC_09".into()];
    let st_orig = standings_for_game(&game).unwrap();
    let st_swap = standings_for_game(&swapped).unwrap();
    assert_eq!(st_orig, st_swap);
    let obs_swap = swapped.observation(0).unwrap();
    assert_eq!(obs.public, obs_swap.public);
    assert_eq!(obs.hand_counts, obs_swap.hand_counts);
    let val_swap =
        action_value_with_details(&obs_swap, Space::Lessons, &PlaySpecificOcc("DUMMY_OCC_00"))
            .expect("projection succeeds after opponent hand swap");
    assert!((val - val_swap).abs() < 1e-9);
    // Also verify single-player helper matches standings.
    let p0_input = scoring_input_for_game_player(&game, 0).unwrap();
    assert_eq!(
        score_with_cards(p0_input, &game.card_set).total,
        st_orig.scores[0].total
    );
}
