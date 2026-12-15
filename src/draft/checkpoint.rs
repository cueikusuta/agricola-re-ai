//! Versioned, server-private persistence for the draft state machine.
//! A checkpoint stores the immutable deal and canonical actions, not a second
//! copy of mutable packets or per-seat histories. Restore rebuilds them through
//! the rule engine. Its digests detect inconsistency, not the identity of a
//! sender. This format must never be sent in place of a DraftObservation.

use super::{replay_draft, DraftAction, DraftMode, DraftSetup, DraftState, DRAFT_SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const FORMAT: &str = "agricola-private-draft-checkpoint";
const CHECKPOINT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    format: String,
    version: u32,
    draft_schema_version: u32,
    setup: DraftSetup,
    actions: Vec<DraftAction>,
    setup_hash: String,
    state_hash: String,
    log_hash: String,
}

/// Encode a server-owned draft. Fails if the supplied state and setup cannot
/// be reproduced exactly from the accepted draft actions. This includes a
/// completed draft, but not any later history added by the resulting game.
pub fn save_draft_checkpoint(setup: &DraftSetup, state: &DraftState) -> Result<String, String> {
    let replayed = rebuild(setup, &state.actions)?;
    if &replayed != state {
        return Err("draft state does not match the replayed setup and actions".into());
    }
    let checkpoint = Checkpoint {
        format: FORMAT.into(),
        version: CHECKPOINT_VERSION,
        draft_schema_version: DRAFT_SCHEMA_VERSION,
        setup: setup.clone(),
        actions: state.actions.clone(),
        setup_hash: hash_setup(setup)?,
        state_hash: state.state_hash(),
        log_hash: state.log_hash(),
    };
    serde_json::to_string(&checkpoint)
        .map_err(|err| format!("cannot encode draft checkpoint: {err}"))
}

/// Restore a server-owned checkpoint without changing any existing draft.
/// The returned setup and state can resume on the reconstructed current
/// token. Only the state's existing per-seat observation may be sent out.
pub fn restore_draft_checkpoint(json: &str) -> Result<(DraftSetup, DraftState), String> {
    let checkpoint: Checkpoint =
        serde_json::from_str(json).map_err(|err| format!("invalid draft checkpoint: {err}"))?;
    if checkpoint.format != FORMAT {
        return Err("invalid private draft checkpoint format".into());
    }
    if checkpoint.version != CHECKPOINT_VERSION {
        return Err("draft checkpoint version mismatch".into());
    }
    if checkpoint.draft_schema_version != DRAFT_SCHEMA_VERSION {
        return Err("draft checkpoint state schema version mismatch".into());
    }
    if hash_setup(&checkpoint.setup)? != checkpoint.setup_hash {
        return Err("draft checkpoint setup hash mismatch".into());
    }
    let state = rebuild(&checkpoint.setup, &checkpoint.actions)?;
    if state.state_hash() != checkpoint.state_hash {
        return Err("draft checkpoint state hash mismatch".into());
    }
    if state.log_hash() != checkpoint.log_hash {
        return Err("draft checkpoint log hash mismatch".into());
    }
    Ok((checkpoint.setup, state))
}

fn hash_setup(setup: &DraftSetup) -> Result<String, String> {
    // Pool order participates in the deal. Also bind entries that were not
    // dealt, since they do not appear in a packet or in any player's history.
    let bytes =
        serde_json::to_vec(setup).map_err(|err| format!("cannot encode draft setup: {err}"))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn rebuild(setup: &DraftSetup, actions: &[DraftAction]) -> Result<DraftState, String> {
    // Check the supported player bound before multiplying. The record limit
    // follows existing rules (a turn selects one kind, two, or a whole hand).
    if !(2..=4).contains(&setup.player_count) {
        return Err("draft checkpoint player count out of range".into());
    }
    let actions_per_seat = match setup.mode {
        DraftMode::Deal7 => 0,
        DraftMode::Draft77 | DraftMode::Draft10_7Sequential => 2 * setup.mode.picks_per_kind(),
        DraftMode::Draft10_7Simultaneous => setup.mode.picks_per_kind(),
        DraftMode::Choose10_7 => 1,
    };
    if actions.len() > setup.player_count * actions_per_seat {
        return Err("draft checkpoint has too many actions".into());
    }
    let state = replay_draft(setup, actions)
        .map_err(|err| format!("draft checkpoint replay failed: {err}"))?;
    // The replayed state is authoritative, including the exact accepted
    // actions (normal picks and deterministic timeout substitutions).
    if state.actions.as_slice() != actions {
        return Err("draft checkpoint actions do not match replay".into());
    }
    Ok(state)
}
