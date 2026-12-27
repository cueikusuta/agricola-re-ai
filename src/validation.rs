//! Validation layering for game state transitions (Issue #255 Phase B,
//! 設計判断 3 段階C: 増分/全件/リプレイの3層分離・契約文書化).
//!
//! Three layers with distinct contracts share one implementation of the
//! per-player invariants (`crate::model::validate_player_state`), so the
//! layers cannot drift:
//!
//! | # | Layer | Entry point | Guarantees | Tolerates | Fallback |
//! |---|-------|-------------|------------|-----------|----------|
//! | 1 | incremental | [`check_incremental`] (work moves), [`check_incremental_resume_completion`] (double-pause continuation), [`check_free_action`] (free actions) | `Pass` only when every `pre`→`post` difference is *proven legal* by the cheap checks — a `Pass` is never a state [`check_full`] rejects | says [`Verdict::Unsure`] instead of guessing for anything not explicitly verified (RNG stream, card ledgers, round transitions, start-player changes) | `Unsure` → the caller must run [`check_full`]; the `check_*_or_full` wrappers below do it automatically |
//! | 2 | full | [`check_full`] | the complete invariant set (thin wrapper over `Game::validate`, the single source of truth); the trust-boundary arbiter | structural state only — it does not prove replay or serialization integrity (layer 3) | none: it *is* the fallback; an `Err` rejects the state |
//! | 3 | replay | [`check_replay`] | layer 2 on the state, plus the recorded event log replays to the same state hash and `save_json`/`load_json` round-trips to the same state hash | self-consistency only — it cannot prove rules correctness or that the log was produced by this engine | none: any mismatch rejects the game at the boundary |
//!
//! Which layer a caller uses:
//!
//! - Search paths (MCTS/PUCT) call the layer-1 wrappers; the cost of a `Pass`
//!   is O(one move), and `Unsure` degrades to layer 2 without accepting
//!   anything invalid.
//! - Commit points, save/load, replay, external data ingestion and
//!   strict/debug tests call layer 2 or layer 3.
//!
//! Soundness contract (review P1-A): `Pass` is returned only when every
//! difference between `pre` and `post` has been *proven legal* by the checks
//! below. Any component the incremental layer does not explicitly verify is
//! either shown unchanged, or downgrades the verdict to `Unsure` so the full
//! validator arbitrates. A `Pass` is never reachable from a post state that
//! `check_full` rejects. This includes `post.cards`, `post.card_set`,
//! `post.delayed_well`, and `post.public.active_player` which are all fully
//! verified or downgraded to `Unsure`. The internal RNG state (`post.rng`) is
//! explicitly excluded from incremental checks and is only validated by
//! `check_full` (if at all) — documented here per review P1-A.

use crate::engine::expected_active_player;
use crate::model::{Game, Space, Tile};

/// Result of incremental validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Incremental checks passed.
    Pass,
    /// Incremental checks found a definite violation.
    Fail(String),
    /// Incremental checks cannot decide; the caller must run full validation.
    Unsure,
}

// =====================================================================
// Layer 2 — full validation (the complete invariant set).
//
// Contract:
//   * Guarantees: every invariant `Game::validate` enforces, and nothing
//     less — it is the single source of truth the other layers arbitrate
//     against.
//   * Tolerates: structural state only. It does NOT prove replay
//     consistency or serialization integrity (layer 3's job).
//   * Fallback: none. It *is* the fallback target of layer 1; an `Err`
//     rejects the state at the trust boundary.
// =====================================================================

/// Full validation — the complete invariant set, identical to `Game::validate`.
///
/// Use at every trust boundary: save/load, replay, external data ingestion,
/// strict/debug tests, and as the arbiter for layer-1 `Unsure` verdicts.
pub fn check_full(game: &Game) -> Result<(), String> {
    game.validate()
}

// =====================================================================
// Layer 1 — incremental validation (fast per-action checks).
//
// Contract:
//   * Guarantees: `Pass` only when every pre→post difference is proven
//     legal by the checks below; a `Pass` is never a state layer 2
//     (`check_full`) rejects (soundness contract, review P1-A/2).
//   * Tolerates: `Verdict::Unsure` instead of guessing. The layer never
//     proves completeness — components it does not explicitly verify are
//     downgraded (`rng`, `cards`, `card_set`, `delayed_well`,
//     `public.active_player` rotation edges, round transitions, …).
//   * Fallback: `Unsure` → the caller MUST run `check_full`; the
//     `check_*_or_full` wrappers at the end of this section do it
//     automatically so no invalid state is ever accepted.
// =====================================================================

/// Fast incremental validation for one mid-round work move.
///
/// `pre` is the committed state before the action; `post` is the state the
/// action produced. Both must describe the same game (same config, player
/// count, round, revealed spaces and hidden deck). If `post` advanced to a
/// new round (last placement, harvest, round reveal), the cheap checks
/// cannot decide and return [`Verdict::Unsure`].
///
/// Soundness contract (review P1-2): `Pass` is returned only when every
/// difference between `pre` and `post` has been *proven legal* by the checks
/// below. Any component the incremental layer does not explicitly verify is
/// either shown unchanged, or downgrades the verdict to `Unsure` so the full
/// validator arbitrates. A `Pass` is never reachable from a post state that
/// `check_full` rejects.
pub fn check_incremental(post: &Game, pre: &Game) -> Verdict {
    if pre.public.round == post.public.round && flail_passed_left(pre, post) {
        return check_flail_placement(pre, post);
    }
    if pre.public.round == post.public.round && d150_recall_happens(pre, post) {
        return check_d150_placement(pre, post);
    }
    if pre.public.round == post.public.round && c022_move_happens(pre, post) {
        return check_c022_placement(pre, post);
    }
    check_incremental_impl(post, pre, PLAIN_MOVE)
}

// E003 passes to the next seat. A zero worker delta, possession alone
// or the disappearance of a used space is not evidence of a return.
fn flail_passed_left(pre: &Game, post: &Game) -> bool {
    let actor = pre.public.active_player;
    let holds = |game: &Game, seat: usize| {
        game.cards
            .hands
            .get(seat)
            .is_some_and(|h| h.iter().any(|id| id == "E003"))
    };
    let Some(left) =
        crate::post_play_destination::left_neighbor_seat(actor, pre.public.players.len())
    else {
        return false;
    };
    holds(pre, actor)
        && !holds(post, actor)
        && !holds(pre, left)
        && holds(post, left)
        && pre.card_set.definition("E003").is_some_and(|card| {
            card.effects
                .contains(&crate::cards::CardEffect::OnPlayReturnWorkerFromSpace {
                    space: crate::model::Space::GrainUtilization,
                })
        })
}

// D150 recall: same shape as the E003 Flail admission, but driven by the
// round-placement-history status flip rather than a hand transfer. The 2nd
// worker placed on a Family Growth space triggers a mid-round retrieval of
// the first placement home before the commit; `used` may shrink (a previously
// used space is vacated) and the net placed delta is zero, so the plain
// one-placement expectation below does not hold. The E003 check above stays
// first: its recall target is GrainUtilization and it hands the played card
// left, D150's has neither.
fn d150_recall_happens(pre: &Game, post: &Game) -> bool {
    let actor = pre.public.active_player;
    // D150 信仰深い配偶者と D094 恐妻家は同じ帰宅メカニズム（ラウンド2人目の
    // アクション後に1人目をVacateSpaceで帰宅）なので、両方をここで捉える。
    if !pre.public.players.get(actor).is_some_and(|player| {
        player
            .played_cards
            .iter()
            .any(|id| id == "D150" || id == "D094")
    }) {
        return false;
    }
    let Some(pre_first) = pre
        .public
        .round_placement_history
        .player_nth_placement(actor, 1)
    else {
        return false;
    };
    if pre_first.status != crate::worker_relocation::PlacementStatus::Active {
        return false;
    }
    let Some(post_first) = post
        .public
        .round_placement_history
        .player_nth_placement(actor, 1)
    else {
        return false;
    };
    post_first.status == crate::worker_relocation::PlacementStatus::RetrievedHome
}

fn c022_hosted_count(game: &Game, actor: usize) -> usize {
    game.public
        .round_placement_history
        .card_hosted_workers
        .iter()
        .filter(|worker| worker.player == actor && worker.card_id == "C022")
        .count()
}

// C022 籠椅子 (Basket Chair): the actor just played C022 and confirmed
// moving the first person placed this work phase onto the card. The
// hosted count rising for the actor in this very transition (plus the
// card newly entering the played area) is the evidence; a hosted worker
// already present in `pre` (the resume segment after a Case A move) is
// handled by the plain checks falling back to full validation via the
// consumed extra-turn flag.
fn c022_move_happens(pre: &Game, post: &Game) -> bool {
    let actor = pre.public.active_player;
    if actor >= pre.public.players.len()
        || !post.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "C022")
    {
        return false;
    }
    c022_hosted_count(post, actor) > c022_hosted_count(pre, actor)
}

fn check_c022_placement(pre: &Game, post: &Game) -> Verdict {
    use crate::worker_relocation::{retrieve_worker_mid_round, ReturnHomeSpacePolicy};
    let actor = pre.public.active_player;
    let Some(placement) = post
        .public
        .round_placement_history
        .records
        .iter()
        .rev()
        .find(|record| record.player == actor)
    else {
        return Verdict::Fail("missing placement for C022".into());
    };
    let current_space = placement.space;
    let mut simulated = pre.search_clone();
    match pre
        .public
        .round_placement_history
        .records
        .iter()
        .find(|record| record.player == actor && record.player_ordinal == 1)
    {
        Some(first) => {
            // Case A: the pre-existing first placement is retrieved and
            // hosted before the current placement commits.
            let Some(first_space) = first.occupied_spaces().first().copied() else {
                return Verdict::Fail("C022 first placement has no space".into());
            };
            if first.status != crate::worker_relocation::PlacementStatus::Active
                || first_space == Space::MeetingPlace
            {
                return Verdict::Fail("C022 first placement is not movable".into());
            }
            if let Err(e) = retrieve_worker_mid_round(
                &mut simulated.public,
                actor,
                first_space,
                ReturnHomeSpacePolicy::VacateSpace,
            ) {
                return Verdict::Fail(e);
            }
            if let Err(e) =
                crate::worker_relocation::place_worker_on_card(&mut simulated.public, actor, "C022")
            {
                return Verdict::Fail(e);
            }
        }
        None => {
            // Case B: the confirmed offer armed the after-commit marker;
            // committing the current placement consumes it and moves
            // that just-committed first worker onto the card.
            let key = crate::cards::per_card_generated::c022::after_commit_marker(actor);
            simulated.public.card_uses.insert(key, 1);
        }
    }
    simulated.commit_worker_placement(actor, current_space);
    let (want, got) = (&simulated.public, &post.public);
    if want.workers_placed != got.workers_placed
        || want.used != got.used
        || want.used_by_player != got.used_by_player
        || want.space_occupants != got.space_occupants
        || want.space_occupant_owner != got.space_occupant_owner
        || want.round_placement_history != got.round_placement_history
    {
        return Verdict::Fail("C022 worker move and placement disagree".into());
    }
    // The subset above is proven; the extra-turn rotation and the rest
    // of the transition are left to full validation.
    Verdict::Unsure
}

fn check_d150_placement(pre: &Game, post: &Game) -> Verdict {
    use crate::worker_relocation::{retrieve_worker_mid_round, ReturnHomeSpacePolicy};

    let actor = pre.public.active_player;
    let Some(placement) = post.public.round_placement_history.records.last() else {
        return Verdict::Fail("missing placement for D150".into());
    };
    if placement.player != actor {
        return Verdict::Fail("invalid placement for D150".into());
    }
    let is_d094 = pre
        .public
        .players
        .get(actor)
        .is_some_and(|player| player.played_cards.iter().any(|id| id == "D094"));
    let valid_space = if is_d094 {
        // D094 恐妻家は部屋の建設（Build Rooms / FarmExpansion）がトリガー。
        matches!(placement.space, Space::FarmExpansion)
    } else {
        // D150 信仰深い配偶者は家族増員がトリガー。発生源はアクション
        // スペースでもカード効果でもよい（2026-12-27 裁定）。
        post.public
            .players
            .get(actor)
            .zip(pre.public.players.get(actor))
            .is_some_and(|(after, before)| after.family > before.family)
    };
    if !valid_space {
        return Verdict::Fail("invalid placement for D150".into());
    }
    // Reproduce the recall on a pre-commit clone: the 1st worker (still
    // Active in `pre`) is retrieved from its occupied space before the
    // current placement commits.
    let Some(first_space) = pre
        .public
        .round_placement_history
        .player_nth_placement(actor, 1)
        .and_then(|record| record.occupied_spaces().first().copied())
    else {
        return Verdict::Fail("D150 recall has no first placement to retrieve".into());
    };
    let mut returned = pre.search_clone();
    if let Err(e) = retrieve_worker_mid_round(
        &mut returned.public,
        actor,
        first_space,
        ReturnHomeSpacePolicy::VacateSpace,
    ) {
        return Verdict::Fail(e);
    }
    let mut expected = returned.search_clone();
    expected.commit_worker_placement(actor, placement.space);
    let (want, got) = (&expected.public, &post.public);
    if want.workers_placed != got.workers_placed
        || want.used != got.used
        || want.used_by_player != got.used_by_player
        || want.space_occupants != got.space_occupants
        || want.space_occupant_owner != got.space_occupant_owner
        || want.round_placement_history != got.round_placement_history
    {
        return Verdict::Fail("D150 worker return and placement disagree".into());
    }
    check_incremental_impl(post, &returned, PLAIN_MOVE)
}

fn check_flail_placement(pre: &Game, post: &Game) -> Verdict {
    use crate::model::Space;
    use crate::worker_relocation::{retrieve_worker_mid_round, ReturnHomeSpacePolicy};

    let actor = pre.public.active_player;
    let Some(placement) = post.public.round_placement_history.records.last() else {
        return Verdict::Fail("missing placement for Flail".into());
    };
    if placement.player != actor
        || !matches!(
            placement.space,
            Space::MeetingPlace
                | Space::MajorImprovement
                | Space::FamilyGrowthWithRoom
                | Space::ModestFamilyGrowth
        )
    {
        return Verdict::Fail("invalid placement for Flail".into());
    }

    // Reproduce the return before running the ordinary one-placement
    // checks. The retrieved space can still hold a different player's worker.
    let mut returned = pre.search_clone();
    if let Err(e) = retrieve_worker_mid_round(
        &mut returned.public,
        actor,
        Space::GrainUtilization,
        ReturnHomeSpacePolicy::VacateSpace,
    ) {
        return Verdict::Fail(e);
    }
    let mut expected = returned.search_clone();
    expected.commit_worker_placement(actor, placement.space);
    let (want, got) = (&expected.public, &post.public);
    if want.workers_placed != got.workers_placed
        || want.used != got.used
        || want.used_by_player != got.used_by_player
        || want.space_occupants != got.space_occupants
        || want.space_occupant_owner != got.space_occupant_owner
        || want.round_placement_history != got.round_placement_history
    {
        return Verdict::Fail("Flail worker return and placement disagree".into());
    }
    check_incremental_impl(post, &returned, PLAIN_MOVE)
}

/// Incremental validation for the completion segment of a resumed work
/// action (double-pause continuation, PR #352 Round 2 P0-2): the action's
/// space/worker bookkeeping was applied by the first segment of the same
/// logical move, so this segment adds no worker and no used space; every
/// other mid-round law is enforced exactly as for a plain move.
pub fn check_incremental_resume_completion(post: &Game, pre: &Game) -> Verdict {
    check_incremental_impl(post, pre, RESUME_COMPLETION)
}

/// Incremental validation for a single logical turn that includes one extra
/// placement onto any action space (currently D151 Spin Doctor on Traveling
/// Players). Only admits the `worker_delta == 2` / `used_added ∈ {1, 2}` shape
/// when the pre-action active player holds D151 and Traveling Players was
/// newly marked used; otherwise enforces `PLAIN_MOVE` so tampering with
/// `workers_placed` still fails closed.
pub fn check_incremental_extra_placement(post: &Game, pre: &Game) -> Verdict {
    let actor = pre.public.active_player;
    let d151_turn = actor < pre.public.players.len()
        && pre.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "D151")
        && !pre.public.used.contains(&Space::TravelingPlayers)
        && post.public.used.contains(&Space::TravelingPlayers);
    let expect = if d151_turn {
        EXTRA_PLACEMENT_MOVE
    } else {
        PLAIN_MOVE
    };
    check_incremental_impl(post, pre, expect)
}

/// Incremental extra-placement validation with automatic fallback to full
/// validation on [`Verdict::Unsure`].
pub fn check_incremental_extra_placement_or_full(post: &Game, pre: &Game) -> Result<(), String> {
    match check_incremental_extra_placement(post, pre) {
        Verdict::Pass => Ok(()),
        Verdict::Fail(e) => Err(e),
        Verdict::Unsure => check_full(post),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DeltaExpectation {
    worker_delta: i32,
    used_added_min: usize,
    used_added_max: usize,
}

/// Delta expectations for a plain mid-round work move: the active player
/// places exactly one worker on exactly one previously unused space.
const PLAIN_MOVE: DeltaExpectation = DeltaExpectation {
    worker_delta: 1,
    used_added_min: 1,
    used_added_max: 1,
};

/// Delta expectations for the completion segment of a resumed work action:
/// the space/worker bookkeeping was applied by the first segment of the same
/// logical move, so this segment adds no worker and no used space. Every
/// other mid-round law is unchanged.
const RESUME_COMPLETION: DeltaExpectation = DeltaExpectation {
    worker_delta: 0,
    used_added_min: 0,
    used_added_max: 0,
};

/// Delta expectations for a turn with one extra placement onto any action
/// space (D151 Spin Doctor): two workers placed, adding 1 used space when the
/// second person joins an occupied space or 2 when it takes a free space.
const EXTRA_PLACEMENT_MOVE: DeltaExpectation = DeltaExpectation {
    worker_delta: 2,
    used_added_min: 1,
    used_added_max: 2,
};

/// E125 / B022: playing either card legitimately raises the actor's work
/// quota by one mid-round — the round-only extra person (see
/// `Game::grant_e125_extra_person` / `Game::grant_b022_extra_person`).
/// Accept exactly that delta and nothing else: the actor's quota grows
/// by 1, every other seat is unchanged, the actor now holds the source
/// card in the played area, and the temporary-worker ledger grew by
/// exactly one entry for that card for the actor.
fn extra_person_quota_grant_delta(pre: &Game, post: &Game, actor: usize) -> bool {
    let pre_quota = &pre.public.work_quota;
    let post_quota = &post.public.work_quota;
    if pre_quota.len() != post_quota.len()
        || actor >= pre_quota.len()
        || actor >= post.public.players.len()
    {
        return false;
    }
    let deltas_ok =
        pre_quota
            .iter()
            .zip(post_quota.iter())
            .enumerate()
            .all(|(seat, (before, after))| {
                let delta = i64::from(*after) - i64::from(*before);
                if seat == actor {
                    delta == 1
                } else {
                    delta == 0
                }
            });
    if !deltas_ok {
        return false;
    }
    // E125 (ReturnToSupply) and B022 (RemoveFromGame) both grant exactly
    // one round-only person on play: quota +1 for the actor and one new
    // temporary-worker ledger entry whose source card is now played.
    ["E125", "B022"].iter().any(|card_id| {
        let entries = |game: &Game| {
            game.public
                .temporary_workers
                .get(&actor)
                .map(|grants| {
                    grants
                        .iter()
                        .filter(|(source, _)| source == card_id)
                        .count()
                })
                .unwrap_or(0)
        };
        entries(post) == entries(pre) + 1
            && post.public.players[actor]
                .played_cards
                .iter()
                .any(|id| id == card_id)
    })
}

fn check_incremental_impl(post: &Game, pre: &Game, expect: DeltaExpectation) -> Verdict {
    // No current placement or resume transition opens or consumes V10 windows.
    if post.turn_flow != pre.turn_flow {
        return Verdict::Fail("unexpected turn flow change".into());
    }
    let simultaneous_stage_changed =
        post.public
            .players
            .iter()
            .zip(&pre.public.players)
            .any(|(a, b)| {
                a.special_ops.simultaneous_placement_stage
                    != b.special_ops.simultaneous_placement_stage
            });
    if !post.turn_flow.is_empty()
        || post.public.consecutive_bonus_remaining != pre.public.consecutive_bonus_remaining
        || simultaneous_stage_changed
        || post.immediate_extra_worker_player != pre.immediate_extra_worker_player
    {
        return Verdict::Unsure;
    }
    // 1. Identity of the game itself.
    if post.config != pre.config {
        return Verdict::Fail("config mutated".into());
    }
    if post.public.players.len() != pre.public.players.len() {
        return Verdict::Fail("player count changed".into());
    }
    if post.public.additional_action_space_enabled != pre.public.additional_action_space_enabled {
        return Verdict::Fail("setting mutated".into());
    }
    // 2. Mid-round only: a new round touches quota/deck/revealed everywhere.
    if post.public.round != pre.public.round || post.public.finished != pre.public.finished {
        return Verdict::Unsure;
    }
    // D134's deferred-skip debt can legitimately move the active seat past
    // the owner's next turn; the incremental rotation check cannot model it,
    // so let full validation verify those transitions.
    if post
        .public
        .players
        .iter()
        .zip(&pre.public.players)
        .any(|(post_player, pre_player)| {
            post_player.special_ops.d134_skip_next_placements > 0
                || pre_player.special_ops.d134_skip_next_placements > 0
        })
    {
        return Verdict::Unsure;
    }
    // 3. Revealed spaces and hidden deck are frozen mid-round.
    if post.public.revealed != pre.public.revealed {
        return Verdict::Fail("revealed changed mid-round".into());
    }
    if post.hidden_round_deck != pre.hidden_round_deck {
        return Verdict::Fail("hidden_round_deck changed mid-round".into());
    }
    // 4. Round-start state that no work move may change. The MeetingPlace
    //    placement legitimately moves the start player, so treat a changed
    //    start player as "cannot decide" rather than a definite violation.
    if post.public.start_player != pre.public.start_player {
        return Verdict::Unsure;
    }
    // E125/B022 play is a legitimate mid-round quota change: the actor's
    // quota grows by exactly one round-only person (see
    // `extra_person_quota_grant_delta`).
    if post.public.work_quota != pre.public.work_quota
        && !extra_person_quota_grant_delta(pre, post, pre.public.active_player)
    {
        return Verdict::Fail("work_quota changed mid-round".into());
    }
    // 5. Exactly one worker placed by the pre-action active player.
    let n = pre.public.players.len();
    if pre.public.active_player >= n {
        return Verdict::Unsure;
    }
    let actor = pre.public.active_player;
    for i in 0..n {
        let delta =
            i32::from(post.public.workers_placed[i]) - i32::from(pre.public.workers_placed[i]);
        if i == actor {
            if delta != expect.worker_delta {
                return Verdict::Fail("active worker placement delta mismatch".into());
            }
        } else if delta != 0 {
            return Verdict::Fail("non-actor worker count changed".into());
        }
    }
    // 5b. Verify post.active_player matches the expected next worker.
    // Round advancement is already excluded above (round == pre.round), so all
    // players should not have placed their full quota yet. If they have, the
    // round would advance and we would have returned Unsure.
    // A094 怠惰な種まき (Lazy Sowman): the follow-up placement of a declined
    // unconditional Sow is the owner's very next turn, so the seat stays active
    // (the engine stamps the PLACING stage for exactly that turn).
    let a094_keeps_turn = post.public.a094_stage(actor) == crate::engine::A094_STAGE_PLACING
        && post.public.active_player == actor
        && post.public.workers_placed[actor] < post.public.work_quota[actor];
    let pair_keeps_turn = (pre.lasso_declared(actor) || pre.d024_declared(actor))
        && post.public.workers_placed[actor] < post.public.work_quota[actor];
    let expected = if pair_keeps_turn || a094_keeps_turn {
        actor
    } else {
        expected_active_player(
            pre.public.active_player,
            &post.public.workers_placed,
            &post.public.work_quota,
        )
    };
    // A D134 Fishing trigger can consume its freshly added skip inside the
    // same action (pre and post debt both zero), so the debt checks above do
    // not see it. Whenever D134 is in play and the produced seat differs from
    // the plain clockwise successor, defer to full validation.
    let d134_in_play = pre
        .public
        .players
        .iter()
        .any(|player| player.played_cards.iter().any(|id| id == "D134"));
    if d134_in_play
        && post.public.active_player
            != expected_active_player(
                pre.public.active_player,
                &post.public.workers_placed,
                &post.public.work_quota,
            )
    {
        return Verdict::Unsure;
    }
    if expected >= n {
        if matches!(
            post.pending.as_ref().map(|p| &p.continuation),
            Some(crate::pending::Continuation::HarvestWindow(_))
                // A029 ビールベンチ: a card-declared optional payment at the
                // RoundEnd returning-home stage pauses the round flow with
                // every worker placed and the round not yet advanced. Like
                // the harvest-window pause above the cheap checks cannot
                // decide, so the full validator arbitrates the paused state.
                | Some(crate::pending::Continuation::AfterWorkPhaseRooms)
                | Some(crate::pending::Continuation::ReturningHome(_))
        ) {
            return Verdict::Unsure;
        }
        // All workers placed but round hasn't advanced — engine invariant broken.
        return Verdict::Fail("all workers placed but round not advanced".into());
    }
    if post.public.active_player != expected {
        return Verdict::Fail("active_player does not match expected next worker".into());
    }
    // 6. Exactly one newly used space; `used` may only grow mid-round. A
    //    previously used space disappearing is a definite violation (the
    //    full validator does not check monotonicity — this catches a class
    //    it would otherwise miss, e.g. tampering that shrinks `used`).
    let removed_used: Vec<_> = pre.public.used.difference(&post.public.used).collect();
    if !removed_used.is_empty() {
        return Verdict::Fail("a used space disappeared mid-round".into());
    }
    let added: Vec<_> = post.public.used.difference(&pre.public.used).collect();
    // A094 怠惰な種まき (Lazy Sowman): the follow-up placement of a declined
    // unconditional Sow may re-enter an already-used action space.
    let a094_reentry = pre.public.a094_stage(actor) == crate::engine::A094_STAGE_PLACING;
    let used_added_ok = if (expect.used_added_min..=expect.used_added_max).contains(&added.len()) {
        true
    } else if added.is_empty() && expect.worker_delta == 1 {
        // A025 Bassinet / A026 Sleeping Corner re-entry: the actor enters an
        // already-used space, so `used` doesn't grow but `workers_placed` does.
        // Legal only when the engine's own shared-entry gate proves it for the
        // space the worker actually landed on (review P1): the single occupant
        // must be a DIFFERENT player (`space_occupant_owner`), and the
        // Bassinet's once-per-round / first-non-accumulating-space conditions
        // (or the Sleeping Corner space match) must hold. Checking only the
        // played_cards presence here previously let a self-share through.
        let placed_space = post.public.space_occupants.iter().find_map(|(space, &n)| {
            (pre.public.space_occupants.get(space).copied().unwrap_or(0) + 1 == n).then_some(*space)
        });
        placed_space
            .map(|space| {
                pre.passive_shared_space_allowed(actor, space)
                    || post.is_swagman_arrival(actor, space)
                    // The printed effect allows ANY space, even an occupied
                    // one; the official errata keeps an occupied Meeting Place
                    // shut and the engine never offers that space.
                    || (a094_reentry && space != Space::MeetingPlace)
            })
            .unwrap_or(false)
    } else {
        false
    };
    if !used_added_ok {
        // C023 雇用契約 (Job Contract): the owner's one placed worker uses
        // Day Laborer and then Lessons, adding exactly those two used
        // spaces while `workers_placed` grows by one. The cheap delta
        // expectations cannot prove that shape, so defer to the full
        // validator (which accounts for `DualOccupied` secondaries)
        // instead of failing a legal move.
        let c023_dual_move = added.len() == 2
            && added.contains(&&Space::DayLaborer)
            && added.contains(&&Space::Lessons)
            && post.public.players[actor]
                .played_cards
                .iter()
                .any(|id| id == "C023")
            && post
                .public
                .round_placement_history
                .records
                .iter()
                .rev()
                .find(|record| record.player == actor)
                .is_some_and(|record| {
                    record.space == Space::DayLaborer
                        && matches!(
                            record.status,
                            crate::worker_relocation::PlacementStatus::DualOccupied {
                                secondary: Space::Lessons
                            }
                        )
                });
        if c023_dual_move {
            return Verdict::Unsure;
        }
        return Verdict::Fail(if expect.worker_delta == 2 {
            "an extra-placement turn must add one or two used spaces".into()
        } else if expect.used_added_max == 1 {
            "a work move must add exactly one used space".into()
        } else {
            "a resumed completion must not add a used space".into()
        });
    }
    if expect.worker_delta == 2 {
        // Defer full legality of both newly occupied spaces to `check_full`
        // rather than returning `Pass` from single-space cheap checks.
        return Verdict::Unsure;
    }
    if expect.used_added_max == 1 && added.len() == 1 {
        let added_space = added[0];
        // 6b. The added space must be available (same logic as full validation).
        // Pre is assumed valid, so we only need to check the newly added space.
        let players = pre.config.players;
        let additional_enabled = pre.public.additional_action_space_enabled;
        let card_set_enabled = pre.card_set.enabled();
        // 6b-i. Disabled additional space.
        if !additional_enabled && added_space.additional_for(players) {
            return Verdict::Fail("disabled additional space used".into());
        }
        // 6b-ii. Multiple mutually-exclusive additional spaces.
        // Count additional spaces in post.used; if > 1, reject.
        let additional_count = post
            .public
            .used
            .iter()
            .filter(|s| s.additional_for(players))
            .count();
        if additional_count > 1 {
            return Verdict::Fail("multiple mutually-exclusive additional spaces used".into());
        }
        if *added_space == Space::ForestClayGap
            && !crate::card_action_space_ops::a162_gap_open(&pre.public, actor)
        {
            return Verdict::Fail("invalid Forest Tallyman placement".into());
        }
        // 6b-iii. Space not in available set.
        let available = pre
            .public
            .available_spaces(players, additional_enabled, card_set_enabled);
        if !available.contains(added_space) {
            return Verdict::Fail("a non-revealed action space was used".into());
        }
    }
    if !crate::card_action_space_ops::a162_gap_history_is_valid(&post.public) {
        return Verdict::Fail("invalid Forest Tallyman placement history".into());
    }
    // 7. Major improvements: the union across market + player tables must keep
    //    every physical major improvement in exactly one location (the same
    //    invariant `check_full` enforces). A work move may move an item
    //    from market to the actor's table, or return an exchanged Fireplace
    //    to the market — but never duplicate or lose an item. Comparing the
    //    per-item multisets is O(market+tables), far cheaper than full
    //    validation, and shares the full validator's semantics.
    {
        let count_items = |market: &[crate::model::Improvement],
                           players: &[crate::model::Player]|
         -> std::collections::BTreeMap<crate::model::Improvement, u32> {
            let mut counts = std::collections::BTreeMap::new();
            for item in market
                .iter()
                .copied()
                .chain(players.iter().flat_map(|p| p.improvements.iter().copied()))
            {
                *counts.entry(item).or_insert(0u32) += 1;
            }
            counts
        };
        let post_counts = count_items(&post.public.improvement_market, &post.public.players);
        let pre_counts = count_items(&pre.public.improvement_market, &pre.public.players);
        if post_counts != pre_counts {
            return Verdict::Fail("major improvement duplicated or missing".into());
        }
        // The market may only contain items that were already in the
        // pre-market, a Fireplace returned via a hearth exchange from a
        // pre-round table, the Pottery returned by playing D060 大製陶所
        // (Large Pottery), or a Clay/Stone Oven returned by playing C060
        // 陶工の小窯. A market is not provably legal mid-round.
        let pre_tables: std::collections::BTreeSet<_> = pre
            .public
            .players
            .iter()
            .flat_map(|p| p.improvements.iter().copied())
            .collect();
        for item in &post.public.improvement_market {
            let in_pre_market = pre.public.improvement_market.contains(item);
            let exchangeable = matches!(
                item,
                crate::model::Improvement::Fireplace2
                    | crate::model::Improvement::Fireplace3
                    | crate::model::Improvement::Hearth4
                    | crate::model::Improvement::Hearth5
                    | crate::model::Improvement::Pottery
                    | crate::model::Improvement::ClayOven
                    | crate::model::Improvement::StoneOven
            ) && pre_tables.contains(item);
            if !in_pre_market && !exchangeable {
                return Verdict::Fail("improvement appeared in market from nowhere".into());
            }
        }
    }
    // 8. Farm invariants. Non-actors cannot change in a work move: verify the
    //    cheap structural bounds and decline (Unsure) if anything looks different.
    //    The actor gets the full shared per-player check.
    //    Non-actor full equality (Player::PartialEq) covers id, pastures, pet,
    //    and all effect-counter fields — any drift downgrades to Unsure→full.
    for (i, player) in post.public.players.iter().enumerate() {
        if i != actor {
            if player.farm.len() != crate::model::FARM_CELLS
                || player.stables_committed() > 4
                || player.fence_budget_used() > 15
                || player.family < 2
                || player.family > 5
                || player.newborns > player.family
            {
                return Verdict::Unsure;
            }
            // Full structural equality for non-actors: any difference (including
            // id, pastures, pet, and all effect-counter fields) is Unsure.
            // The cheap bounds above remain as definite Fail guards matching
            // check_full's hard errors.
            if player != &pre.public.players[i] {
                return Verdict::Unsure;
            }
            continue;
        }
        // E093 牽引役 (Motivator) adds one round-only person on top of the
        // family, recorded in the temporary ledger; every other bound stays
        // exact.
        if crate::model::validate_player_state_with_granted_persons(
            &post.public.work_quota,
            &post.public.workers_placed,
            post.public.granted_persons(i),
            i,
            player,
        )
        .is_err()
        {
            return Verdict::Fail("actor farm invariants violated".into());
        }
    }
    // 9. Tile-kind aggregate for the actor: a placement can add tiles but
    //    never demolish them mid-round (rooms/fields/pastures only grow).
    let count_tiles = |p: &crate::model::Player| {
        let mut rooms = 0usize;
        let mut fields = 0usize;
        let mut pastures = 0usize;
        for cell in &p.farm {
            match cell.tile {
                Tile::Room => rooms += 1,
                Tile::Field { .. } => fields += 1,
                Tile::Pasture { .. } => pastures += 1,
                Tile::Empty => {}
            }
        }
        (rooms, fields, pastures)
    };
    let (pre_rooms, pre_fields, pre_pastures) = count_tiles(&pre.public.players[actor]);
    let (post_rooms, post_fields, post_pastures) = count_tiles(&post.public.players[actor]);
    if post_rooms < pre_rooms || post_fields < pre_fields || post_pastures < pre_pastures {
        return Verdict::Fail("actor demolished tiles in a work move".into());
    }
    // 11. `accumulations` may only decrease (the placed space pays out);
    //     unseen growth or unknown keys decline to the full validator.
    for (space, post_n) in &post.public.accumulations {
        match pre.public.accumulations.get(space) {
            Some(pre_n) if post_n <= pre_n => {}
            _ => return Verdict::Unsure,
        }
    }
    if post.public.accumulations.len() > pre.public.accumulations.len() {
        return Verdict::Unsure;
    }
    // 11b. `card_accumulations`: card effects may legally modify per-card
    //      stored resources mid-round, and the cheap checks cannot prove the
    //      delta sound (which card, which resource, which amount). Any change
    //      therefore downgrades to Unsure so the full validator arbitrates —
    //      mirroring the soundness contract applied to other bookkeeping
    //      ledgers (PR #327's bonus_points pattern).
    if post.public.card_accumulations != pre.public.card_accumulations {
        return Verdict::Unsure;
    }
    // 11c. `space_extra_goods` (Issue #794): card effects or worker collection
    //      may legally add/remove heterogeneous goods on action spaces; defer
    //      to the full validator when the ledger changed.
    if post.public.space_extra_goods != pre.public.space_extra_goods {
        return Verdict::Unsure;
    }
    // 12. post.cards: mid-round checks.
    //     - hands.len() must equal player count (full validator rejects otherwise).
    if post.cards.hands.len() != n {
        return Verdict::Fail("card hand count mismatch".into());
    }
    //     - card_set disabled => hands must be empty (full validator enforces).
    if !post.card_set.enabled() && post.cards != pre.cards {
        return Verdict::Fail("cards changed while card_set disabled".into());
    }
    //     - non-actor hand differences -> Unsure (passive card effects possible).
    //     - undealt differences -> Unsure.
    //     - actor hand: multiset post ⊆ pre (cards only removed via play).
    //       Removed multiset must equal played_cards multiset addition.
    {
        let pre_actor_hand: std::collections::BTreeMap<_, _> =
            pre.cards.hands[actor]
                .iter()
                .fold(std::collections::BTreeMap::new(), |mut acc, id| {
                    *acc.entry(id.clone()).or_insert(0usize) += 1;
                    acc
                });
        let post_actor_hand: std::collections::BTreeMap<_, _> = post.cards.hands[actor]
            .iter()
            .fold(std::collections::BTreeMap::new(), |mut acc, id| {
                *acc.entry(id.clone()).or_insert(0usize) += 1;
                acc
            });
        // Check post ⊆ pre for actor hand.
        for (id, count) in &post_actor_hand {
            let pre_count = pre_actor_hand.get(id).copied().unwrap_or(0);
            if *count > pre_count {
                return Verdict::Unsure;
            }
        }
        // Check removed cards match played_cards additions.
        let mut removed = std::collections::BTreeMap::new();
        for (id, pre_count) in &pre_actor_hand {
            let post_count = post_actor_hand.get(id).copied().unwrap_or(0);
            if *pre_count > post_count {
                removed.insert(id.clone(), pre_count - post_count);
            }
        }
        // Compute played_added as exact per-ID multiset count delta (post - pre where positive).
        // This catches duplicate pushes of already-played IDs which the old membership check missed.
        let pre_played: std::collections::BTreeMap<_, _> = pre.public.players[actor]
            .played_cards
            .iter()
            .fold(std::collections::BTreeMap::new(), |mut acc, id| {
                *acc.entry(id.clone()).or_insert(0usize) += 1;
                acc
            });
        let post_played: std::collections::BTreeMap<_, _> = post.public.players[actor]
            .played_cards
            .iter()
            .fold(std::collections::BTreeMap::new(), |mut acc, id| {
                *acc.entry(id.clone()).or_insert(0usize) += 1;
                acc
            });
        let mut played_added = std::collections::BTreeMap::new();
        for (id, post_count) in &post_played {
            let pre_count = pre_played.get(id).copied().unwrap_or(0);
            if *post_count > pre_count {
                played_added.insert(id.clone(), post_count - pre_count);
            }
        }
        // Explicit duplicate guard: any ID occurring more than once in post.played_cards is tampering.
        // Real engine cannot produce duplicates (cards::play removes from hand by value, then pushes once),
        // and full validation rejects duplicate IDs globally (Err "card missing, duplicate or unknown").
        for count in post_played.values() {
            if *count > 1 {
                return Verdict::Fail("actor played_cards contains duplicate card ID".into());
            }
        }
        if removed != played_added {
            return Verdict::Unsure;
        }
        // Non-actor hands: any difference -> Unsure.
        for i in 0..n {
            if i == actor {
                continue;
            }
            if post.cards.hands[i] != pre.cards.hands[i] {
                return Verdict::Unsure;
            }
        }
        // Undealt: any difference -> Unsure.
        if post.cards.undealt != pre.cards.undealt {
            return Verdict::Unsure;
        }
    }
    // 12b. Actor card consistency: card_points delta must equal points of newly played cards.
    // Free actions don't play cards (engine.rs execute_free has no cards::play calls), so this
    // applies only to work moves. If played_cards changes, the points delta must match exactly.
    {
        let pre_actor = &pre.public.players[actor];
        let post_actor = &post.public.players[actor];
        let played_delta: i32 = post_actor.card_points - pre_actor.card_points;
        // Compute multiset difference of played_cards.
        let pre_played: std::collections::BTreeMap<_, _> =
            pre_actor
                .played_cards
                .iter()
                .fold(std::collections::BTreeMap::new(), |mut acc, id| {
                    *acc.entry(id.clone()).or_insert(0usize) += 1;
                    acc
                });
        let post_played: std::collections::BTreeMap<_, _> = post_actor.played_cards.iter().fold(
            std::collections::BTreeMap::new(),
            |mut acc, id| {
                *acc.entry(id.clone()).or_insert(0usize) += 1;
                acc
            },
        );
        // Cards cannot be removed from played_cards in a work move (engine has no such path).
        for (id, pre_count) in &pre_played {
            let post_count = post_played.get(id).copied().unwrap_or(0);
            if *pre_count > post_count {
                return Verdict::Fail("actor played_cards lost cards in work move".into());
            }
        }
        // Newly added played cards.
        let mut played_added = std::collections::BTreeMap::new();
        for (id, post_count) in &post_played {
            let pre_count = pre_played.get(id).copied().unwrap_or(0);
            if *post_count > pre_count {
                played_added.insert(id.clone(), post_count - pre_count);
            }
        }
        if !played_added.is_empty() {
            // Sum points of newly played cards.
            let set = &post.card_set;
            let mut expected_points_delta = 0i32;
            for (id, count) in &played_added {
                if let Some(card) = set.definition(id) {
                    expected_points_delta =
                        match expected_points_delta.checked_add(card.points * (*count as i32)) {
                            Some(v) => v,
                            None => {
                                return Verdict::Fail("card points delta overflow".into());
                            }
                        };
                } else {
                    // Unknown card ID in played_cards — full validator will reject.
                    return Verdict::Fail("actor played_cards contains unknown card ID".into());
                }
            }
            // card_set disabled => no cards can be played (hands empty, played_cards empty).
            if !set.enabled() {
                if played_delta != 0 || !played_added.is_empty() {
                    return Verdict::Fail(
                        "card_points/played_cards changed while card_set disabled".into(),
                    );
                }
            } else if played_delta != expected_points_delta {
                return Verdict::Fail(
                    "actor card_points inconsistent with played_cards delta".into(),
                );
            }
        } else if played_delta != 0 {
            // No played_cards change but card_points changed — invalid.
            return Verdict::Fail("actor card_points changed without played_cards delta".into());
        }
    }
    //     Engine has no path that swaps card_set mid-game (grep-confirmed).
    //     Different valid card_set -> Unsure (full accepts, incremental cannot prove).
    if !std::sync::Arc::ptr_eq(&post.card_set, &pre.card_set) {
        return Verdict::Unsure;
    }
    // 14. post.delayed_well: Well purchase adds entries; engine path is complex.
    //     Downgrade to Unsure→full (soundness: Fail only for proven violations).
    if post.delayed_well != pre.delayed_well {
        return Verdict::Unsure;
    }
    Verdict::Pass
}

/// Incremental validation with automatic fallback to full validation.
pub(crate) fn check_stock_protector_followup(
    post: &Game,
    pre: &Game,
    placement_already_applied: bool,
) -> Result<(), String> {
    let actor = pre.public.active_player;
    if post.public.active_player != actor
        || post.public.workers_placed[actor] >= post.public.work_quota[actor]
        || post.public.round != pre.public.round
    {
        return Err("invalid B094 turn continuation".into());
    }
    // Validate everything else against the ordinary rotation. This exception
    // is reachable only from the resolved, actor-owned B094 continuation.
    let mut ordinary = post.clone();
    ordinary.public.active_player = expected_active_player(
        actor,
        &ordinary.public.workers_placed,
        &ordinary.public.work_quota,
    );
    if placement_already_applied {
        check_incremental_resume_completion_or_full(&ordinary, pre)?;
    } else {
        check_incremental_or_full(&ordinary, pre)?;
    }
    check_full(post)
}

pub fn check_incremental_or_full(post: &Game, pre: &Game) -> Result<(), String> {
    match check_incremental(post, pre) {
        Verdict::Pass => Ok(()),
        Verdict::Fail(e) => Err(e),
        Verdict::Unsure => check_full(post),
    }
}

/// Incremental validation for the completion segment of a resumed work
/// action (double-pause continuation) with automatic fallback to full
/// validation. The segment adds no worker and no used space; every other
/// mid-round law is enforced by [`check_incremental_resume_completion`].
pub fn check_incremental_resume_completion_or_full(post: &Game, pre: &Game) -> Result<(), String> {
    match check_incremental_resume_completion(post, pre) {
        Verdict::Pass => Ok(()),
        Verdict::Fail(e) => Err(e),
        Verdict::Unsure => check_full(post),
    }
}

/// Fast incremental validation for one free action (not a work move).
///
/// `pre` is the committed state before the action; `post` is the state the
/// action produced. Both must describe the same game (same config, player
/// count, round, revealed spaces and hidden deck).
///
/// `actor` is the player who performed the free action. This may differ from
/// `pre.public.active_player` because free actions can be taken out of turn.
///
/// Free actions do NOT place a worker or add a used space. They can change:
/// - Actor's supply (conversions, discards, cooking, baking)
/// - Actor's farm (fence building, plowing, sowing - but these are work moves usually)
/// - Actor's played_cards, improvements (for card effects)
/// - Actor's animals/pastures (rearrangement during breeding)
/// - Accumulations (taking from them)
///
/// Free actions must NOT change:
/// - Non-actor state (supply, cards, farm, fences, house, family, newborns, improvements)
/// - Round, revealed, hidden_round_deck, work_quota, start_player (except meeting place but that's a work move)
/// - Used spaces, workers_placed
/// - Major improvement multiset
/// - Accumulations can only decrease
pub fn check_free_action(post: &Game, pre: &Game, actor: usize) -> Verdict {
    if post.turn_flow != pre.turn_flow
        || post.public.consecutive_bonus_remaining != pre.public.consecutive_bonus_remaining
        || post.immediate_extra_worker_player != pre.immediate_extra_worker_player
    {
        return Verdict::Fail("free action changed turn flow".into());
    }
    if !post.turn_flow.is_empty() {
        return Verdict::Unsure;
    }
    // 1. Identity of the game itself.
    if post.config != pre.config {
        return Verdict::Fail("config mutated".into());
    }
    let n = pre.public.players.len();
    if post.public.players.len() != n {
        return Verdict::Fail("player count changed".into());
    }
    if actor >= n {
        return Verdict::Fail("actor index out of bounds".into());
    }
    if post.public.additional_action_space_enabled != pre.public.additional_action_space_enabled {
        return Verdict::Fail("setting mutated".into());
    }
    // 2. Free actions don't advance round.
    if post.public.round != pre.public.round || post.public.finished != pre.public.finished {
        return Verdict::Unsure;
    }
    // 3. Revealed spaces and hidden deck are frozen.
    if post.public.revealed != pre.public.revealed {
        return Verdict::Fail("revealed changed mid-round".into());
    }
    if post.hidden_round_deck != pre.hidden_round_deck {
        return Verdict::Fail("hidden_round_deck changed mid-round".into());
    }
    // 4. Start player and work quota unchanged.
    if post.public.start_player != pre.public.start_player {
        return Verdict::Unsure;
    }
    // E125/B022 play is a legitimate mid-round quota change (see
    // `extra_person_quota_grant_delta`).
    if post.public.work_quota != pre.public.work_quota
        && !extra_person_quota_grant_delta(pre, post, actor)
    {
        return Verdict::Fail("work_quota changed mid-round".into());
    }
    // 5. Workers placed MUST NOT change (free actions don't place workers).
    for i in 0..n {
        if post.public.workers_placed[i] != pre.public.workers_placed[i] {
            return Verdict::Fail("workers_placed changed in free action".into());
        }
    }
    // 6. Used spaces MUST NOT change (free actions don't use spaces).
    if post.public.used != pre.public.used {
        return Verdict::Fail("used changed in free action".into());
    }
    // 7. Major improvements: the union across market + player tables must keep
    //    every physical major improvement in exactly one location.
    {
        let count_items = |market: &[crate::model::Improvement],
                           players: &[crate::model::Player]|
         -> std::collections::BTreeMap<crate::model::Improvement, u32> {
            let mut counts = std::collections::BTreeMap::new();
            for item in market
                .iter()
                .copied()
                .chain(players.iter().flat_map(|p| p.improvements.iter().copied()))
            {
                *counts.entry(item).or_insert(0u32) += 1;
            }
            counts
        };
        let post_counts = count_items(&post.public.improvement_market, &post.public.players);
        let pre_counts = count_items(&pre.public.improvement_market, &pre.public.players);
        if post_counts != pre_counts {
            return Verdict::Fail("major improvement duplicated or missing".into());
        }
        // Same market-origin rule as the work-move validator above: a
        // Fireplace returned via a hearth exchange, the Pottery returned by
        // playing D060 大製陶所, or a Clay/Stone Oven returned by playing C060
        // 陶工の小窯 may newly appear in the market.
        let pre_tables: std::collections::BTreeSet<_> = pre
            .public
            .players
            .iter()
            .flat_map(|p| p.improvements.iter().copied())
            .collect();
        for item in &post.public.improvement_market {
            let in_pre_market = pre.public.improvement_market.contains(item);
            let exchangeable = matches!(
                item,
                crate::model::Improvement::Fireplace2
                    | crate::model::Improvement::Fireplace3
                    | crate::model::Improvement::Hearth4
                    | crate::model::Improvement::Hearth5
                    | crate::model::Improvement::Pottery
                    | crate::model::Improvement::ClayOven
                    | crate::model::Improvement::StoneOven
            ) && pre_tables.contains(item);
            if !in_pre_market && !exchangeable {
                return Verdict::Fail("improvement appeared in market from nowhere".into());
            }
        }
    }
    // 8. Non-actors cannot change in a free action: verify the
    //    cheap structural bounds and decline (Unsure) if anything looks different.
    //    The actor gets full shared per-player check for farm invariants.
    //    Non-actor full equality (Player::PartialEq) covers id, pastures, pet,
    //    and all effect-counter fields — any drift downgrades to Unsure→full.
    for (i, player) in post.public.players.iter().enumerate() {
        if i != actor {
            if player.farm.len() != crate::model::FARM_CELLS
                || player.stables_committed() > 4
                || player.fence_budget_used() > 15
                || player.family < 2
                || player.family > 5
                || player.newborns > player.family
            {
                return Verdict::Unsure;
            }
            // Full structural equality for non-actors: any difference (including
            // id, pastures, pet, and all effect-counter fields) is Unsure.
            // The cheap bounds above remain as definite Fail guards matching
            // check_full's hard errors.
            if player != &pre.public.players[i] {
                return Verdict::Unsure;
            }
            continue;
        }
        // Actor: validate farm invariants (shared with full validator)
        // E093 牽引役 (Motivator) adds one round-only person on top of the
        // family, recorded in the temporary ledger; every other bound stays
        // exact.
        if crate::model::validate_player_state_with_granted_persons(
            &post.public.work_quota,
            &post.public.workers_placed,
            post.public.granted_persons(i),
            i,
            player,
        )
        .is_err()
        {
            return Verdict::Fail("actor farm invariants violated".into());
        }
    }
    // 9. Tile-kind aggregate for the actor: free actions can add tiles (plow/sow)
    //    but never demolish them.
    let count_tiles = |p: &crate::model::Player| {
        let mut rooms = 0usize;
        let mut fields = 0usize;
        let mut pastures = 0usize;
        for cell in &p.farm {
            match cell.tile {
                crate::model::Tile::Room => rooms += 1,
                crate::model::Tile::Field { .. } => fields += 1,
                crate::model::Tile::Pasture { .. } => pastures += 1,
                crate::model::Tile::Empty => {}
            }
        }
        (rooms, fields, pastures)
    };
    let (pre_rooms, pre_fields, pre_pastures) = count_tiles(&pre.public.players[actor]);
    let (post_rooms, post_fields, post_pastures) = count_tiles(&post.public.players[actor]);
    if post_rooms < pre_rooms || post_fields < pre_fields || post_pastures < pre_pastures {
        return Verdict::Fail("actor demolished tiles in a free action".into());
    }
    // 10. `accumulations` may only decrease (the free action takes from them);
    //     unseen growth or unknown keys decline to the full validator.
    for (space, post_n) in &post.public.accumulations {
        match pre.public.accumulations.get(space) {
            Some(pre_n) if post_n <= pre_n => {}
            _ => return Verdict::Unsure,
        }
    }
    if post.public.accumulations.len() > pre.public.accumulations.len() {
        return Verdict::Unsure;
    }
    // 11. Animal accumulations same rule.
    for (space, post_n) in &post.public.animal_accumulations {
        match pre.public.animal_accumulations.get(space) {
            Some(pre_n) if post_n <= pre_n => {}
            _ => return Verdict::Unsure,
        }
    }
    if post.public.animal_accumulations.len() > pre.public.animal_accumulations.len() {
        return Verdict::Unsure;
    }
    // 11b. `card_accumulations` must not change in a free action: the free
    //      executor has no card-effect dispatch (same certainty as
    //      `card_uses`/`bonus_points` in PR #327's free-action contract),
    //      so any difference is a definite violation.
    if post.public.card_accumulations != pre.public.card_accumulations {
        return Verdict::Fail("card_accumulations changed in free action".into());
    }
    if post.public.players[actor].e148_reserved_spaces
        != pre.public.players[actor].e148_reserved_spaces
    {
        return Verdict::Fail("e148_reserved_spaces changed in free action".into());
    }
    if post.public.space_extra_goods != pre.public.space_extra_goods {
        return Verdict::Unsure;
    }
    // 12. active_player must not change in a free action.
    if post.public.active_player != pre.public.active_player {
        return Verdict::Fail("active_player changed in free action".into());
    }
    // 13. post.cards: free action checks.
    if post.cards.hands.len() != n {
        return Verdict::Fail("card hand count mismatch".into());
    }
    if !post.card_set.enabled() && post.cards != pre.cards {
        return Verdict::Fail("cards changed while card_set disabled".into());
    }
    {
        let pre_actor_hand: std::collections::BTreeMap<_, _> =
            pre.cards.hands[actor]
                .iter()
                .fold(std::collections::BTreeMap::new(), |mut acc, id| {
                    *acc.entry(id.clone()).or_insert(0usize) += 1;
                    acc
                });
        let post_actor_hand: std::collections::BTreeMap<_, _> = post.cards.hands[actor]
            .iter()
            .fold(std::collections::BTreeMap::new(), |mut acc, id| {
                *acc.entry(id.clone()).or_insert(0usize) += 1;
                acc
            });
        // Check post ⊆ pre for actor hand (free actions don't play cards from hand).
        for (id, count) in &post_actor_hand {
            let pre_count = pre_actor_hand.get(id).copied().unwrap_or(0);
            if *count > pre_count {
                return Verdict::Unsure;
            }
        }
        // Free actions don't add to played_cards, so hand should be unchanged or have
        // cards removed only by card effects (which we can't fully verify -> Unsure).
        let mut removed = std::collections::BTreeMap::new();
        for (id, pre_count) in &pre_actor_hand {
            let post_count = post_actor_hand.get(id).copied().unwrap_or(0);
            if *pre_count > post_count {
                removed.insert(id.clone(), pre_count - post_count);
            }
        }
        // Review P1-A/2 counterexample: if actor hand changed in free action, that's a
        // definite violation (execute_free never touches hands). Fail instead of Unsure.
        if !removed.is_empty() {
            return Verdict::Fail("actor hand changed in free action".into());
        }
        // Actor played_cards must not change in free action (no cards::play calls in execute_free).
        // Use exact Vec equality (sequence + multiplicity) — any change including duplicate pushes is a violation.
        if post.public.players[actor].played_cards != pre.public.players[actor].played_cards {
            return Verdict::Fail("actor played_cards changed in free action".into());
        }
        // Actor card_points must not change in free action.
        if pre.public.players[actor].card_points != post.public.players[actor].card_points {
            return Verdict::Fail("actor card_points changed in free action".into());
        }
        // Non-actor hands: any difference -> Unsure.
        for i in 0..n {
            if i == actor {
                continue;
            }
            if post.cards.hands[i] != pre.cards.hands[i] {
                return Verdict::Unsure;
            }
        }
        // Undealt: any difference -> Unsure.
        if post.cards.undealt != pre.cards.undealt {
            return Verdict::Unsure;
        }
    }
    // 14. post.card_set: Arc pointer equality required.
    if !std::sync::Arc::ptr_eq(&post.card_set, &pre.card_set) {
        return Verdict::Unsure;
    }
    // 15. post.delayed_well: Well purchase not possible in free action, but downgrade.
    if post.delayed_well != pre.delayed_well {
        return Verdict::Unsure;
    }
    Verdict::Pass
}

/// Incremental free-action validation with automatic fallback to full validation.
pub fn check_free_action_or_full(post: &Game, pre: &Game, actor: usize) -> Result<(), String> {
    match check_free_action(post, pre, actor) {
        Verdict::Pass => Ok(()),
        Verdict::Fail(e) => Err(e),
        Verdict::Unsure => check_full(post),
    }
}

/// Validation for V10 \FreeAction::CardAnytime\ actions, which may legitimately
/// update \card_uses\, \card_uses_game\, \card_accumulations\,
/// ound_space_deliveries\, \improvement_market\, or house material while
/// keeping \ctive_player\, hands, and \played_cards\ intact.
pub fn check_card_anytime_or_full(post: &Game, pre: &Game, actor: usize) -> Result<(), String> {
    // D053 Tea House (Issue #3460) is the one declarable anytime action
    // whose printed effect IS passing the turn: declaring it advances
    // active_player to the next seat with a person left while
    // workers_placed stays untouched. That transition is legal only for
    // the exact D053 skip shape, so it is carved out narrowly here:
    // actor owns D053, the card_uses cap was recorded by this action,
    // the actor still has exactly one worker placed (the skipped
    // second person), and the new active player still has a person to
    // place. Every other CardAnytime keep-the-turn invariant below
    // (hands, played_cards, full state) still applies.
    let is_d053_skip = post.public.active_player != pre.public.active_player
        && post.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "D053")
        && pre.public.card_uses.get("D053").copied().unwrap_or(0) == 0
        && post.public.card_uses.get("D053").copied().unwrap_or(0) == 1
        && post.public.workers_placed[actor] == 1
        && pre.public.workers_placed[actor] == 1
        && post.public.workers_placed[post.public.active_player]
            < post.public.work_quota[post.public.active_player];
    let is_e062_skip = post.public.active_player != pre.public.active_player
        && post.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "E062")
        && pre.public.card_uses.get("E062").copied().unwrap_or(0) == 0
        && post.public.card_uses.get("E062").copied().unwrap_or(0) == 1
        && post.public.workers_placed[actor] == pre.public.workers_placed[actor]
        && post.public.work_quota == pre.public.work_quota
        && post.public.workers_placed[post.public.active_player]
            < post.public.work_quota[post.public.active_player];
    if post.public.active_player != pre.public.active_player && !is_d053_skip && !is_e062_skip {
        return Err("active_player changed in card anytime free action".into());
    }
    if post.cards.hands != pre.cards.hands {
        return Err("hands changed in card anytime free action".into());
    }
    if post.public.players[actor].played_cards != pre.public.players[actor].played_cards {
        return Err("actor played_cards changed in card anytime free action".into());
    }
    check_full(post)
}

// =====================================================================
// Layer 3 — replay validation (save/load/replay round-trip consistency).
//
// Contract:
//   * Guarantees: (a) the state satisfies layer 2 (`check_full`);
//     (b) the recorded event log, replayed from the same initial setup
//     (config, card set, drafted hands, first start player), reproduces
//     the exact `state_hash`; (c) `save_json` -> `load_json` round-trips
//     to the same `state_hash` — and `load_json` itself re-verifies the
//     complete event chain, the stamped integrity hash and the version
//     metadata, so the serialized form cannot smuggle in a state the
//     log does not support.
//   * Tolerates: self-consistency only. It does NOT prove rules
//     correctness, nor that the log was produced by this engine — a
//     faithfully recorded illegal game would still fail layer 2's
//     invariants or the engine's per-action validation during replay,
//     but layer 3 adds no rule judgement of its own.
//   * Applies only to committed games with a complete, hash-checked
//     event log. Hypothetical search positions (`record_events=false`)
//     log nothing, so their replay trivially mismatches — never call
//     this layer on them.
//   * Fallback: none. Any mismatch rejects the game at the boundary.
// =====================================================================

/// Replay validation — save/load/replay round-trip consistency.
///
/// The single entry point for trust boundaries where a game crosses a
/// serialization boundary: restoring a save, replaying a recorded log,
/// ingesting external game data. It runs all three gates in order and
/// fails on the first mismatch with a message naming the gate:
///
/// 1. [`check_full`] — the complete invariant set on the state itself.
/// 2. `Game::replay_with_setup_and_start_player_inner` on the recorded
///    log, starting from the same initial setup the game recorded
///    (`log.initial_hands` / `log.initial_start_player_override`), with
///    pause-at-end handling exactly as `Game::load_json` uses it — so a
///    game paused mid-action replays to the paused state, not past it.
/// 3. `save_json` -> `load_json`, which additionally re-verifies the
///    full event chain and the stamped integrity hash.
///
/// Gates 2 and 3 compare `state_hash` values: equality means the log
/// and the serialized form describe exactly this state, including
/// hidden state covered by the hash (`rng`, `delayed_well`, `pending`).
pub fn check_replay(game: &Game) -> Result<(), String> {
    // Gate 1: the state itself must satisfy the complete invariant set.
    check_full(game)?;
    // Gate 2: replaying the recorded event log must reproduce the state.
    let replayed = Game::replay_with_setup_and_start_player_inner(
        game.config.clone(),
        game.card_set.card_set().clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
        game.pending.is_some(),
    )
    .map_err(|error| format!("replay failed: {error}"))?;
    if replayed.state_hash() != game.state_hash() {
        return Err("replayed state hash differs from the recorded state".into());
    }
    // Gate 3: the JSON save must restore to the same state hash.
    let saved = game
        .save_json()
        .map_err(|error| format!("save_json failed: {error}"))?;
    let restored = Game::load_json(&saved).map_err(|error| format!("load_json failed: {error}"))?;
    if restored.state_hash() != game.state_hash() {
        return Err("restored state hash differs from the saved state".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
