//! Budgeted play loop and decision resolution helpers.
//! Split from `src/policy.rs` with no behavior changes.

use super::*;

pub fn play_to_end(
    game: &mut Game,
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
) -> Result<(), String> {
    play_to_end_with_harvest_policy(game, space_policy, detail_policy, &SimpleHarvestDetails)
}
pub fn play_to_end_with_harvest_policy(
    game: &mut Game,
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    harvest_policy: &dyn HarvestDetailPolicy,
) -> Result<(), String> {
    play_to_end_observed(game, space_policy, detail_policy, harvest_policy, |_, _| {})
}

/// Same loop as `play_to_end_with_harvest_policy`, but reports the wall-clock
/// duration of each *complete* decision (action-space selection plus detail
/// generation) to `on_decision` as `(acting_player, nanoseconds)`. The observer
/// never changes game state, choices, or RNG streams, so action-only replay
/// stays identical to the unobserved path.
pub fn play_to_end_observed(
    game: &mut Game,
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    harvest_policy: &dyn HarvestDetailPolicy,
    mut on_decision: impl FnMut(usize, u64),
) -> Result<(), String> {
    play_to_end_with_budget(
        game,
        space_policy,
        detail_policy,
        harvest_policy,
        None,
        |outcome| on_decision(outcome.player, outcome.elapsed_ns),
    )
}

/// The guaranteed-legal automatic detail generation used as a fallback.
///
/// `SimpleDetails` returns one legal action for every available space, so a
/// decision never ends without a legal action even when the configured detail
/// policy declines or the budget is already spent.
pub fn fallback_detail(obs: &Observation, space: Space) -> Option<Action> {
    SimpleDetails.produce(obs, space)
}

/// Which seats a whole-decision budget applies to (#167 A review P1).
///
/// A wall-clock budget makes a decision machine-dependent, so applying it to a
/// seat that is not being measured silently changes the opponent's behaviour and
/// can even change a replay. Only the seat under evaluation may be budgeted;
/// every other seat keeps the clock-free, reproducible path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetScope {
    /// No seat is budgeted (equivalent to no budget at all).
    NoSeats,
    /// Every seat is budgeted. Only for a game where the whole game, not one
    /// seat, is the thing being timed; never for a paired comparison.
    AllSeats,
    /// Only this seat is budgeted; all other seats keep their historical
    /// behaviour and determinism.
    FocusSeat(usize),
}

/// A resolved budget plus the seats it may apply to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetedDecisions {
    pub spec: DecisionBudgetSpec,
    pub scope: BudgetScope,
}

impl BudgetedDecisions {
    /// The evaluation shape: only the focus seat is time-budgeted.
    pub fn focus_only(spec: DecisionBudgetSpec, seat: usize) -> Self {
        Self {
            spec,
            scope: BudgetScope::FocusSeat(seat),
        }
    }

    pub fn all_seats(spec: DecisionBudgetSpec) -> Self {
        Self {
            spec,
            scope: BudgetScope::AllSeats,
        }
    }

    pub fn applies_to(&self, seat: usize) -> bool {
        match self.scope {
            BudgetScope::NoSeats => false,
            BudgetScope::AllSeats => true,
            BudgetScope::FocusSeat(focus) => focus == seat,
        }
    }
}

/// Play a game to the end under a **whole-decision** wall-clock budget (#167 A).
///
/// Unlike [`play_to_end_observed`], this bounds selection *and* detail
/// generation with one budget: the search receives
/// [`crate::decision_budget::DecisionBudget::search_deadline`] (the decision
/// deadline minus the detail reserve), and details receive the decision
/// deadline. When the budget is
/// already spent by the time details would start, or the detail policy declines,
/// the decision falls back to [`fallback_detail`] instead of failing the game.
///
/// The budget applies **only to the seats in `budget.scope`** (#167 A review
/// P1). Every other seat takes the pre-#167 path exactly: no clock, no fallback
/// substitution, and the same reproducible choices for a fixed RNG seed. A
/// paired comparison must therefore use [`BudgetedDecisions::focus_only`], never
/// [`BudgetedDecisions::all_seats`].
///
/// `decision_budget = None` keeps the historical behaviour for every seat.
/// `simulation-capped` evaluation must use `None` so replays stay identical.
///
/// Every decision is reported to `on_decision`, including the fallback flags and
/// the measured overshoot (budgeted seats only). The overshoot is a measurement:
/// a running function cannot be preempted, so no real-time guarantee is made.
pub fn play_to_end_with_budget(
    game: &mut Game,
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    harvest_policy: &dyn HarvestDetailPolicy,
    decision_budget: Option<BudgetedDecisions>,
    mut on_decision: impl FnMut(DecisionOutcome),
) -> Result<(), String> {
    // Reuse the card definition vector between decisions. The observation is
    // consumed before the action is applied, so the definitions can be handed
    // back unchanged for the next ply (identical values, no behaviour change).
    let mut obs_definitions: Option<(
        std::sync::Arc<crate::cards::IndexedCardSet>,
        Vec<crate::cards::CardDefinition>,
    )> = None;
    for _ in 0..320 {
        if game.public.finished {
            return Ok(());
        }
        let acting = game.public.active_player;
        let obs = game.observation_cached(acting, &mut obs_definitions)?;
        let legal = game.legal_spaces();
        if legal.is_empty() {
            return Err(format!(
                "no legal move in round {} for player {}",
                game.public.round, acting
            ));
        }
        // Deterministic per-decision RNG: the policy never advances the rule engine RNG.
        // This preserves action-only replay, and reveals neither hidden deck nor round RNG.
        let decision_index = game.log.events.len() as u64;
        let mut choice_rng = ChaCha8Rng::seed_from_u64(
            game.log.action_seed ^ decision_index.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        );
        // Only the seats in scope get a clock (#167 A review P1). Everyone else
        // takes the pre-#167 path, so an opponent's choices cannot drift with the
        // wall clock and a replay cannot change because a budget was configured.
        let seat_budget = decision_budget.filter(|budget| budget.applies_to(acting));
        let (action, outcome) = {
            let shared_card_set = Some(game.card_set.card_set());
            resolve_decision_with_clock_and_set(
                &obs,
                &legal,
                space_policy,
                detail_policy,
                &mut choice_rng,
                seat_budget.map(|budget| budget.spec.resolve()),
                shared_card_set,
            )?
        };
        on_decision(outcome);
        let chosen = action.space;
        game.recycle_observation_definitions(obs, &mut obs_definitions);
        apply_policy_action(game, action, harvest_policy)
            .map_err(|e| format!("policy action {:?} failed: {}", chosen, e))?;
    }
    if game.public.finished {
        Ok(())
    } else {
        Err("move limit exceeded".into())
    }
}

/// C126 is a voluntary exchange, not permission to guess a human's answer.
/// The simulation policy takes the printed effects in order, retaining the
/// wood and clay and declining the optional stone. Use the same transactions
/// as a player so the log contains every choice and can be replayed.
pub(crate) fn apply_policy_action(
    game: &mut Game,
    action: Action,
    harvest_policy: &dyn HarvestDetailPolicy,
) -> Result<(), String> {
    use crate::pending::{PendingKind, PendingResolution, Transition};
    let actor = game.public.active_player;
    let c126 = action.space == Space::DayLaborer
        && game.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "C126");
    let original_error = if c126 {
        "policy action needs a player decision".to_owned()
    } else {
        if !game.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "E122")
        {
            return game.apply_with_harvest_policy(action, harvest_policy);
        }
        let mut first = game.clone();
        let original_error = match first.apply_with_harvest_policy(action.clone(), harvest_policy) {
            Ok(()) => {
                *game = first;
                return Ok(());
            }
            Err(error) => error,
        };
        // The strict path can commit one of its existing defaults and still
        // fail at a later pause. Retry from the original, not the trial.
        original_error
    };

    // Harvest resume uses the built-in details. Do not substitute these
    // for the caller's own feeding and breeding policy.
    if game.will_harvest_after_work() && !harvest_policy.permits_default_resume_harvest() {
        return Err(original_error);
    }

    // Commit only if the entire action can be resolved without another
    // player's input. Interactive and strict one-shot APIs remain unchanged.
    let mut next = game.clone();
    let mut step = next.apply_with_plans(action, None, None, harvest_policy)?;
    for _ in 0..DEFAULT_EVENT_BUDGET {
        let Transition::Paused(ref decision) = step else {
            *game = next;
            return Ok(());
        };
        let answer = match &decision.kind {
            PendingKind::ChooseGain {
                source_card,
                options,
            } if decision.player == actor && source_card == "E122" => {
                let supply = &next.public.players[actor].supply;
                let chosen = options
                    .iter()
                    .filter(|c| matches!(c.good, Good::Wood | Good::Clay))
                    .min_by_key(|c| (supply.get(c.good), c.good != Good::Wood))
                    .cloned()
                    .ok_or_else(|| original_error.clone())?;
                PendingResolution::ChooseGain { chosen }
            }
            PendingKind::ChooseTriggerOrder { triggers, .. }
                if decision.player == actor && triggers.iter().any(|(id, _, _)| id == "C126") =>
            {
                PendingResolution::ChooseTriggerOrder {
                    chosen_order: (0..triggers.len()).collect(),
                }
            }
            PendingKind::Custom {
                source_card,
                payload,
            } if decision.player == actor
                && source_card == "C126"
                && payload["type"] == "after_worker_optional"
                && payload["action"] == "optional_exchange" =>
            {
                PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                }
            }
            _ => decision
                .headless_default_resolution()
                .ok_or_else(|| original_error.clone())?,
        };
        step = next.resolve_pending_and_resume(answer)?;
    }
    if matches!(step, Transition::Completed) {
        *game = next;
        return Ok(());
    }
    Err("policy action did not converge".into())
}

/// Resolve exactly one decision under an optional whole-decision budget.
///
/// This is the single implementation of "select a space, then generate its
/// details, inside one wall-clock window". The play loop and the profiling
/// binary both call it, so a measurement can never come from a different code
/// path than the one that runs games.
///
/// Without a budget the historical contract is preserved: a refusing policy is
/// an error, and nothing is measured or substituted. With `Some(spec)` the
/// returned action is always legal even when the search or the detail policy
/// gives up.
pub fn resolve_decision(
    obs: &Observation,
    legal: &[Space],
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    rng: &mut ChaCha8Rng,
    decision_budget: Option<DecisionBudgetSpec>,
) -> Result<(Action, DecisionOutcome), String> {
    resolve_decision_with_clock(
        obs,
        legal,
        space_policy,
        detail_policy,
        rng,
        decision_budget.map(|spec| spec.resolve()),
    )
}

/// Use an already-started budget, including a caller's observation and
/// candidate preparation in the same clock. Clock-free callers are unchanged.
pub(crate) fn resolve_decision_with_clock(
    obs: &Observation,
    legal: &[Space],
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    rng: &mut ChaCha8Rng,
    budget: Option<DecisionBudget>,
) -> Result<(Action, DecisionOutcome), String> {
    resolve_decision_with_clock_and_set(obs, legal, space_policy, detail_policy, rng, budget, None)
}

/// Same as [`resolve_decision_with_clock`], with an already-available
/// [`crate::cards::CardSet`] shared with the guaranteed-legal fallback generator so the
/// candidate filter never deep-clones `obs.card_definitions`. The actions and
/// fallback decisions are identical to the `None` path.
fn resolve_decision_with_clock_and_set(
    obs: &Observation,
    legal: &[Space],
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    rng: &mut ChaCha8Rng,
    budget: Option<DecisionBudget>,
    shared_card_set: Option<&crate::cards::CardSet>,
) -> Result<(Action, DecisionOutcome), String> {
    let decision_start = Instant::now();
    // A manual D066 bake is a real action, but its optional exchange is not
    // a guaranteed source of grain for the automatic detail policy. The same
    // holds for Cultivation when the engine's legality (`can_sow` also
    // accepts card-field sow targets such as E072) exceeds the automatic
    // detail generator's farmyard-only plantings: the declined space must
    // stay out of the automatic choice instead of failing the game on the
    // engine's empty-detail "must cultivate" guard.
    // The same guard applies to every space the engine lists but the
    // guaranteed-legal fallback generator cannot detail (e.g. Lessons /
    // ExtraLessons / MajorImprovement when the only playable cards in
    // hand have no producible detail): stay out of the automatic choice
    // instead of failing the whole game with "detail policy declined".
    // The space itself remains legal for explicit details.
    let producible: Vec<Space> = legal
        .iter()
        .copied()
        .filter(|&space| {
            SimpleDetails
                .produce_with_card_set(obs, space, shared_card_set)
                .is_some()
        })
        .collect();

    // D023 開拓者の魂 (Pioneering Spirit): the owner-only space stays listed
    // for its whole R3-5 window, but its only action is the plain Renovation,
    // so an owner who can pay no renovation quote holds a space whose details
    // the automatic generator cannot produce. As with the two spaces above,
    // the declined space must stay out of the automatic choice instead of
    // failing the game; the space itself remains legal for explicit details.

    let filtered;
    let legal = if producible.len() < legal.len() {
        filtered = producible;
        filtered.as_slice()
    } else {
        legal
    };
    if legal.is_empty() {
        return Err("no legal move".into());
    }
    let acting = obs.player_id;
    let selected = space_policy.select_with_deadline(
        obs,
        legal,
        rng,
        budget.map(|budget| budget.search_deadline()),
    );
    let selection_fallback = selected.is_none();
    let chosen = match selected {
        Some(space) => space,
        // Without a budget the historical contract stands: a policy that
        // refuses is an error, not something to paper over. With a budget the
        // decision must still end in a legal action, and `legal` is non-empty,
        // so the first legal space is the documented last resort (search
        // policies already return their own evaluated fallback before returning
        // `None`).
        None if budget.is_some() => legal[0],
        None => return Err("policy refused selection".into()),
    };
    let budget_exhausted_before_details = budget.map(|b| b.is_expired()).unwrap_or(false);
    let detail_start = Instant::now();
    let produced = if budget_exhausted_before_details {
        // The search used the whole budget: hand the decision to the cheap,
        // guaranteed-legal detail generator instead of letting a slow detail
        // policy run past the ceiling.
        None
    } else {
        detail_policy.produce_with_deadline(obs, chosen, budget.map(|budget| budget.deadline()))
    };
    let detail_fallback = produced.is_none();
    let detail_declined = detail_fallback && !budget_exhausted_before_details;
    let action = match produced {
        Some(action) => action,
        None if budget.is_some() => SimpleDetails
            .produce_with_card_set(obs, chosen, shared_card_set)
            .ok_or_else(|| format!("no legal detail for {:?} for player {}", chosen, acting))?,
        None => return Err("detail policy declined".into()),
    };
    let detail_ns = detail_start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
    let elapsed_ns = budget
        .map(|clock| clock.elapsed())
        .unwrap_or_else(|| decision_start.elapsed())
        .as_nanos()
        .min(u128::from(u64::MAX)) as u64;
    let budget_ms = budget.map(|budget| budget.limit_ms()).unwrap_or(0);
    let overshoot_ns = budget
        .map(|budget| {
            u64::try_from(budget.elapsed().saturating_sub(budget.limit()).as_nanos())
                .unwrap_or(u64::MAX)
        })
        .unwrap_or(0);
    Ok((
        action,
        DecisionOutcome {
            player: acting,
            budget_ms,
            elapsed_ns,
            overshoot_ns,
            detail_ns,
            selection_fallback,
            detail_fallback,
            detail_declined,
            budget_exhausted_before_details,
        },
    ))
}

#[cfg(test)]
mod hotpath_profile_tmp {
    use super::*;
    use crate::benchmark::SeatPolicies;
    use crate::cards::card_set_for_game;
    use crate::evaluation::{DetailAwareEvaluationPolicy, WeightedEvaluationPolicy};
    use std::time::Instant;

    #[test]
    fn profile_play_loop_breakdown() {
        let set = card_set_for_game(2, true);
        let details = CardChoiceDetails;
        let eval = DetailAwareEvaluationPolicy {
            weights: WeightedEvaluationPolicy {
                prior_weight: 0.5,
                state_weight: 2.0,
            },
            details: &details,
        };
        let greedy = GreedyPolicy;
        let mut obs_ns = 0u64;
        let mut legal_ns = 0u64;
        let mut fallback_ns = 0u64;
        let mut select_ns = 0u64;
        let mut detail_ns = 0u64;
        let mut apply_ns = 0u64;
        let mut decisions = 0u64;
        let mut clone_ns = 0u64;
        let mut clone_count = 0u64;
        let mut whole_ns = 0u64;
        let mut obs_definitions: Option<(
            std::sync::Arc<crate::cards::IndexedCardSet>,
            Vec<crate::cards::CardDefinition>,
        )> = None;

        for seed in 901..905u64 {
            for swapped in [false, true] {
                let config = Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                };
                let mut game = Game::with_cards(config, set.clone()).unwrap();
                let seats = if swapped {
                    SeatPolicies {
                        seats: [&greedy, &eval],
                    }
                } else {
                    SeatPolicies {
                        seats: [&eval, &greedy],
                    }
                };
                let t_whole = Instant::now();
                for _ in 0..320 {
                    if game.public.finished {
                        break;
                    }
                    let actor = game.public.active_player;
                    let t = Instant::now();
                    let obs = game
                        .observation_cached(actor, &mut obs_definitions)
                        .unwrap();
                    obs_ns += t.elapsed().as_nanos() as u64;
                    let t = Instant::now();
                    let legal = game.legal_spaces();
                    legal_ns += t.elapsed().as_nanos() as u64;
                    let t = Instant::now();
                    let shared = Some(game.card_set.card_set());
                    let producible: Vec<Space> = legal
                        .iter()
                        .copied()
                        .filter(|&space| {
                            SimpleDetails
                                .produce_with_card_set(&obs, space, shared)
                                .is_some()
                        })
                        .collect();
                    fallback_ns += t.elapsed().as_nanos() as u64;
                    let filtered_legal: &[Space] = if producible.len() < legal.len() {
                        &producible
                    } else {
                        &legal
                    };
                    let decision_index = game.log.events.len() as u64;
                    let mut rng = ChaCha8Rng::seed_from_u64(
                        game.log.action_seed ^ decision_index.wrapping_mul(0x9E37_79B9_7F4A_7C15),
                    );
                    let t = Instant::now();
                    let chosen = seats
                        .select_with_deadline(&obs, filtered_legal, &mut rng, None)
                        .unwrap();
                    select_ns += t.elapsed().as_nanos() as u64;
                    let t = Instant::now();
                    let action = details.produce_with_deadline(&obs, chosen, None).unwrap();
                    detail_ns += t.elapsed().as_nanos() as u64;
                    game.recycle_observation_definitions(obs, &mut obs_definitions);
                    let t = Instant::now();
                    apply_policy_action(&mut game, action, &SimpleHarvestDetails).unwrap();
                    apply_ns += t.elapsed().as_nanos() as u64;
                    decisions += 1;
                    let t = Instant::now();
                    let copy = game.clone();
                    std::hint::black_box(&copy);
                    clone_ns += t.elapsed().as_nanos() as u64;
                    clone_count += 1;
                }
                whole_ns += t_whole.elapsed().as_nanos() as u64;
            }
        }
        let ms = |ns: u64| ns as f64 / 1e6;
        panic!(
            "HOTPATH_PROFILE decisions={} obs_ms={:.1} legal_ms={:.1} fallback_ms={:.1} select_ms={:.1} detail_ms={:.1} apply_ms={:.1} clone_ms={:.1} clone_avg_us={:.1} whole_ms={:.1}",
            decisions,
            ms(obs_ns),
            ms(legal_ns),
            ms(fallback_ns),
            ms(select_ns),
            ms(detail_ns),
            ms(apply_ns),
            ms(clone_ns),
            clone_ns as f64 / clone_count as f64 / 1000.0,
            ms(whole_ns),
        );
    }
}
