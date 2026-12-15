//! Draft checkpoints are replayed server-side, not served as observations.
use agricola_re_ai::draft::{
    cpu_choice, cpu_pick, restore_draft_checkpoint, save_draft_checkpoint, Direction, DraftAction,
    DraftMode, DraftPhase, DraftPool, DraftRuleset, DraftSetup, DraftState,
};
use serde_json::{json, Value};

fn setup(mode: DraftMode, player_count: usize) -> DraftSetup {
    DraftSetup {
        mode,
        ruleset: DraftRuleset::explicit(
            "checkpoint-fixture",
            Direction::Right,
            Direction::Right,
            true,
        ),
        pool: DraftPool::new(
            (0..46).map(|i| format!("occ-{i:02}")).collect(),
            (0..47).map(|i| format!("minor-{i:02}")).collect(),
        ),
        player_count,
        seed: 0xf35c_49d0_ab12_fe88,
        deck_version: "checkpoint-test-pool-v1".into(),
    }
}

fn next_action(state: &mut DraftState) {
    let seat = state.pending_seats().into_iter().next().unwrap();
    let token = state.current_token();
    let observation = state.observe(seat, token).unwrap();
    match state.phase {
        DraftPhase::Drafting => {
            let pick = cpu_pick(&observation).unwrap();
            state
                .commit_pick(seat, token, pick.occupation, pick.minor)
                .unwrap();
        }
        DraftPhase::Choosing => {
            let (occupations, minors) = cpu_choice(&observation).unwrap();
            state
                .commit_choice(seat, token, occupations, minors)
                .unwrap();
        }
        DraftPhase::Complete => panic!("already complete"),
    }
}

fn assert_same_view(original: &DraftState, restored: &DraftState) {
    assert_eq!(original.current_token(), restored.current_token());
    for seat in 0..original.player_count {
        let original_view = original.observe(seat, original.current_token()).unwrap();
        let restored_view = restored.observe(seat, restored.current_token()).unwrap();
        assert_eq!(restored_view, original_view);
        let public = serde_json::to_value(&restored_view).unwrap();
        for private in [
            "setup",
            "seed",
            "packets",
            "actions",
            "commitments",
            "discarded",
            "state_hash",
            "log_hash",
            "setup_hash",
            "draft_schema_version",
        ] {
            assert!(
                public.get(private).is_none(),
                "private field {private} in observation"
            );
        }
    }
}

fn restore(setup: &DraftSetup, state: &DraftState) -> DraftState {
    let encoded = save_draft_checkpoint(setup, state).unwrap();
    let (restored_setup, restored_state) = restore_draft_checkpoint(&encoded).unwrap();
    assert_eq!(&restored_setup, setup);
    assert_eq!(restored_setup.seed, setup.seed);
    assert_eq!(restored_state.state_hash(), state.state_hash());
    assert_eq!(restored_state.log_hash(), state.log_hash());
    assert_eq!(&restored_state, state);
    assert_same_view(state, &restored_state);
    assert_eq!(
        save_draft_checkpoint(&restored_setup, &restored_state).unwrap(),
        encoded
    );
    restored_state
}

#[test]
fn all_modes_and_player_counts_resume_partial_drafts_to_the_same_deal() {
    for mode in [
        DraftMode::Deal7,
        DraftMode::Draft77,
        DraftMode::Draft10_7Simultaneous,
        DraftMode::Draft10_7Sequential,
        DraftMode::Choose10_7,
    ] {
        for players in 2..=4 {
            let setup = setup(mode, players);
            let mut original = setup.start().unwrap();
            restore(&setup, &original);
            if original.is_complete() {
                continue;
            }
            next_action(&mut original);
            assert!(!original.is_complete());
            assert!(original.commitments.iter().any(Option::is_some));
            assert!(original.commitments.iter().any(Option::is_none));
            let mut restored = restore(&setup, &original);

            // Check again across the next change of round/phase, not only
            // while choices are still buffered before the first exchange.
            let round_before = original.round;
            while !original.is_complete() {
                next_action(&mut original);
                next_action(&mut restored);
                assert_eq!(restored.current_token(), original.current_token());
                if original.round != round_before && !original.is_complete() {
                    restored = restore(&setup, &restored);
                    break;
                }
            }
            while !original.is_complete() {
                next_action(&mut original);
                next_action(&mut restored);
            }
            assert_eq!(restored.final_hands(), original.final_hands());
            assert_eq!(restored.log_hash(), original.log_hash());
            assert_eq!(restored.state_hash(), original.state_hash());
            restore(&setup, &restored);
        }
    }
}

fn contains_exact_string(value: &Value, needle: &str) -> bool {
    match value {
        Value::Array(values) => values.iter().any(|v| contains_exact_string(v, needle)),
        Value::Object(values) => values.values().any(|v| contains_exact_string(v, needle)),
        Value::String(value) => value == needle,
        _ => false,
    }
}

#[test]
fn timeout_checkpoint_keeps_buffered_private_picks_out_of_other_observations() {
    let mut setup = setup(DraftMode::Draft10_7Simultaneous, 4);
    setup.ruleset.decision_time_limit_ms = Some(125);
    let mut state = setup.start().unwrap();
    let token = state.current_token();
    let expected_hidden = state.observe(3, token).unwrap().legal_picks()[0].clone();
    state.commit_timeout_pick(3, token).unwrap();
    assert!(
        matches!(state.actions.as_slice(), [DraftAction::TimeoutPick(event)]
        if event.seat == 3 && event.round == 1 && event.limit_ms == 125)
    );

    let mut restored = restore(&setup, &state);
    let restored_pick = restored.commitments[3].as_ref().unwrap();
    assert_eq!(restored_pick, state.commitments[3].as_ref().unwrap());
    for id in [
        expected_hidden.occupation,
        expected_hidden.minor,
        restored_pick.occupation.clone(),
        restored_pick.minor.clone(),
    ]
    .into_iter()
    .flatten()
    {
        for seat in 0..3 {
            let view = restored.observe(seat, restored.current_token()).unwrap();
            assert!(!contains_exact_string(
                &serde_json::to_value(view).unwrap(),
                &id
            ));
        }
    }
    assert_eq!(restored.pending_seats(), vec![0, 1, 2]);
    while !state.is_complete() {
        next_action(&mut state);
        next_action(&mut restored);
    }
    assert_eq!(restored, state);
}

#[test]
fn incompatible_versions_and_inconsistent_contents_are_rejected() {
    let setup = setup(DraftMode::Draft10_7Simultaneous, 2);
    let mut state = setup.start().unwrap();
    next_action(&mut state);
    let expected = save_draft_checkpoint(&setup, &state).unwrap();
    let checkpoint: Value = serde_json::from_str(&expected).unwrap();

    for (field, value, error) in [
        ("format", json!("unrelated"), "checkpoint format"),
        ("version", json!(0), "checkpoint version"),
        ("draft_schema_version", json!(0), "state schema version"),
        ("setup_hash", json!("0".repeat(64)), "setup hash"),
        ("state_hash", json!("0".repeat(64)), "state hash"),
        ("log_hash", json!("0".repeat(64)), "log hash"),
        ("actions", json!([]), "state hash"),
    ] {
        let mut changed = checkpoint.clone();
        changed[field] = value;
        assert!(restore_draft_checkpoint(&changed.to_string())
            .unwrap_err()
            .contains(error));
    }

    let mut changed = checkpoint.clone();
    changed["setup"]["seed"] = json!(setup.seed - 1);
    assert!(restore_draft_checkpoint(&changed.to_string())
        .unwrap_err()
        .contains("setup hash"));

    // Reordering an unused part of the pool still changes the saved setup.
    let initial = setup.start().unwrap();
    let left: Vec<_> = setup
        .pool
        .occupations
        .iter()
        .enumerate()
        .filter(|(_, id)| !initial.packets.iter().any(|p| p.cards.contains(id)))
        .map(|(idx, _)| idx)
        .take(2)
        .collect();
    let mut reordered = setup.clone();
    reordered.pool.occupations.swap(left[0], left[1]);
    assert_eq!(reordered.start().unwrap(), initial);
    changed["setup"] = serde_json::to_value(reordered).unwrap();
    assert!(restore_draft_checkpoint(&changed.to_string())
        .unwrap_err()
        .contains("setup hash"));

    let mut changed = checkpoint.clone();
    changed["actions"][0]["seat"] = json!(2);
    assert!(restore_draft_checkpoint(&changed.to_string())
        .unwrap_err()
        .contains("replay failed"));

    let mut changed = checkpoint.clone();
    let action = changed["actions"][0].clone();
    changed["actions"] = json!(vec![action; 2 * setup.mode.picks_per_kind() + 1]);
    assert!(restore_draft_checkpoint(&changed.to_string())
        .unwrap_err()
        .contains("too many actions"));

    let mut changed = checkpoint.clone();
    changed["packets"] = json!([]);
    assert!(restore_draft_checkpoint(&changed.to_string())
        .unwrap_err()
        .contains("unknown field"));
    assert!(restore_draft_checkpoint("{").is_err());

    // Attempting these restores does not mutate the caller's original draft.
    assert_eq!(save_draft_checkpoint(&setup, &state).unwrap(), expected);
}

#[test]
fn capture_refuses_state_or_setup_not_produced_by_the_recorded_log() {
    let setup = setup(DraftMode::Draft77, 3);
    let mut state = setup.start().unwrap();
    next_action(&mut state);
    let mut another_setup = setup.clone();
    let occupation_packet = state
        .packets
        .iter()
        .find(|packet| packet.kind == agricola_re_ai::draft::CardKind::Occupation)
        .unwrap();
    let first = another_setup
        .pool
        .occupations
        .iter()
        .position(|id| *id == occupation_packet.cards[0])
        .unwrap();
    let second = another_setup
        .pool
        .occupations
        .iter()
        .position(|id| *id == occupation_packet.cards[1])
        .unwrap();
    another_setup.pool.occupations.swap(first, second);
    assert!(save_draft_checkpoint(&another_setup, &state).is_err());

    let mut inconsistent = state.clone();
    inconsistent.event_index += 1;
    assert!(save_draft_checkpoint(&setup, &inconsistent).is_err());

    let mut wrong_history = state.clone();
    wrong_history.history[0].clear();
    wrong_history.validate_invariants().unwrap();
    assert!(save_draft_checkpoint(&setup, &wrong_history).is_err());
}
