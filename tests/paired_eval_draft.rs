//! Issue #676: exercise the actual binary against the existing verified pool.
use agricola_re_ai::cards::verified_basic_card_set;
use agricola_re_ai::draft::{Direction, DraftMode, DraftRuleset, DraftSetup};
use agricola_re_ai::draft_ai::{run_draft, DraftAiKind};
use agricola_re_ai::draft_game::{card_catalog, pool_from_card_set, start_game_from_draft};
use agricola_re_ai::Config;
use serde_json::Value;
use std::fs;
use std::process::Command;

fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_paired_eval"));
    cmd.args("--seed-start 778 --block-start 0 --blocks 1 --candidate greedy --baseline random --opponent random --additional-action-space false".split_ascii_whitespace());
    cmd
}

#[test]
fn both_arms_and_both_seats_use_the_same_real_draft_and_replay() {
    let file = std::env::temp_dir().join(format!("paired-676-{}.jsonl", std::process::id()));
    let out = command()
        .args("--players 2 --cards verified --draft 10_7 --output".split_ascii_whitespace())
        .arg(&file)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = fs::read_to_string(&file).unwrap();
    fs::remove_file(file).unwrap();

    // Compute the expected deal via the independent, untimed draft AI runner.
    // A random redeal with identical metadata in all four rows must fail.
    let cards = verified_basic_card_set(2).unwrap();
    let mut ruleset = DraftRuleset::explicit(
        "paired-2p-10-7-right-v1",
        Direction::Right,
        Direction::Right,
        true,
    );
    ruleset.decision_time_limit_ms = Some(10_000);
    let setup = DraftSetup {
        mode: DraftMode::Draft10_7Simultaneous,
        ruleset,
        pool: pool_from_card_set(&cards),
        player_count: 2,
        seed: 778,
        deck_version: cards.content_hash(),
    };
    let state = run_draft(
        &setup,
        &[DraftAiKind::CardValue; 2],
        778,
        &card_catalog(&cards),
    )
    .unwrap();
    let game = start_game_from_draft(
        &state,
        cards,
        Config {
            players: 2,
            seed: 778,
            additional_action_space_enabled: false,
        },
    )
    .unwrap();
    assert_eq!(state.discarded.len(), 12);
    assert_eq!(text.lines().count(), 4);
    for (i, line) in text.lines().enumerate() {
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row["arm_id"], if i < 2 { "candidate" } else { "baseline" });
        assert_eq!(row["candidate_seat"], i % 2);
        assert_eq!(row["draft"], "10_7");
        assert_eq!(row["draft_state_hash"], state.state_hash());
        assert_eq!(row["draft_replay_hash"], state.log_hash());
        assert_eq!(row["draft_start_player"], state.start_player);
        assert_eq!(row["draft_initial_game_hash"], game.log.initial_state_hash);
        assert_eq!(row["draft_replay_verified"], true);
        assert_eq!(row["draft_timeout_count"], 0);
        assert_eq!(row["draft_timeouts"], serde_json::json!([]));
        assert_eq!(row["rounds_completed"], 14);
        assert_eq!(row["replay_verified"], true);
        for id in state.kind_of.keys() {
            assert!(!line.contains(&format!("\"{id}\"")), "leaked card {id}");
        }
    }
}

#[test]
fn invalid_draft_conditions_are_rejected_before_writing_output() {
    let file =
        std::env::temp_dir().join(format!("paired-676-invalid-{}.jsonl", std::process::id()));
    for args in [
        "--players 2 --draft 10_7",
        "--players 4 --cards verified --draft 10_7",
        "--players 2 --cards verified --draft choose_10_7",
        "--players 2 --cards verified --draft-pick-budget-ms 5",
        "--players 2 --cards verified --draft 10_7 --draft-pick-budget-ms 0",
        "--players 2 --cards verified --draft 10_7 --draft-pick-budget-ms 60001",
    ] {
        let out = command()
            .args(args.split_ascii_whitespace())
            .arg("--output")
            .arg(&file)
            .output()
            .unwrap();
        assert!(!out.status.success(), "accepted {args:?}");
        assert!(!file.exists());
    }
}
