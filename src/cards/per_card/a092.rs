// A092 養父母 (Adoptive Parents) - per-card definition and native rotation hook.
// Plain line comments only: this file is included by build.rs inside a module.
//
// The printed occupation has no play cost or prerequisite and stays in the
// played area. During the owner's theoretical turn, the owner may pay 1 food
// to let one offspring gained this round take an action. Acceptance records a
// separate A092 grant; it never changes the ordinary `work_quota`. The adopted
// placement increments `workers_placed` and is marked as adopted so validation
// can distinguish it from an illegal excess ordinary placement. The child is
// no longer counted as a newborn. Declining leaves the child newborn and ends
// that owner's adoption offer for this round.

use crate::breeding::BreedingPlan;
use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use crate::model::{Game, Good, HARVEST_ROUNDS};
use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};

/// Returns the CardDefinition for A092 養父母.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A092".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        // The rotation hook is native, like D024's simultaneous-placement
        // hook. No generic CardEffect is needed for this timing rule.
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn has_card(game: &Game, player: usize) -> bool {
    game.card_set.definition("A092").is_some()
        && game.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "A092")
}

fn eligible(game: &Game, player: usize, allow_open_offer: bool) -> bool {
    let Some(state) = game.public.players.get(player) else {
        return false;
    };
    let round = game.public.round;
    let ops = &state.special_ops;
    has_card(game, player)
        && state.newborns > 0
        && (allow_open_offer || ops.a092_offer_round == 0)
        && ops.a092_declined_round != round
        && ops.a092_next_worker_adopted == 0
        && game.public.workers_placed[player] >= game.public.work_quota[player]
        && game.public.a092_ordinary_placed(player) >= game.public.work_quota[player]
        && ops.a092_adopted_placements == ops.a092_granted_workers
}

/// Find the first exhausted seat whose theoretical turn is reached before an
/// ordinary or already-granted worker turn. A seat with any remaining worker
/// stops the scan: A092 never interrupts another player's active turn.
fn offer_player_from(game: &Game, current: usize, allow_open_offer: bool) -> Option<usize> {
    if game.public.finished || (!allow_open_offer && game.pending.is_some()) {
        return None;
    }
    let n = game.public.players.len();
    if n == 0 || current >= n {
        return None;
    }
    for offset in 1..=n {
        let player = (current + offset) % n;
        if game.public.a092_seat_has_worker(player) {
            return None;
        }
        if eligible(game, player, allow_open_offer) {
            return Some(player);
        }
    }
    None
}

fn offer_player_impl(game: &Game, allow_open_offer: bool) -> Option<usize> {
    offer_player_from(game, game.public.active_player, allow_open_offer)
}

/// Return the first exhausted seat whose theoretical turn is reached before
/// an ordinary worker turn.
pub(crate) fn offer_player(game: &Game) -> Option<usize> {
    offer_player_impl(game, false)
}

/// Open the A092 yes/no offer at `player`'s theoretical turn. The decision
/// uses the existing Custom pending payload; no new continuation variant is
/// needed. Harvest plans, when supplied by the work transaction, are retained
/// so a decline can continue the same harvest and acceptance can carry them
/// to the adopted action.
pub(crate) fn offer(
    game: &mut Game,
    player: usize,
    feeding: Option<&[FeedingPlan]>,
    breeding: Option<&[BreedingPlan]>,
) -> Result<(), String> {
    if offer_player(game) != Some(player) {
        return Err("A092 offer is not at the owner's theoretical turn".into());
    }
    if feeding.is_some() != breeding.is_some() {
        return Err("A092 harvest feeding and breeding plans must be supplied together".into());
    }
    let round = game.public.round;
    let rotation_from = game.public.active_player;
    let can_accept = game.public.players[player].supply.food >= 1;
    let mut context = serde_json::json!({
        "a092": true,
        "round": round,
        "rotation_from": rotation_from,
        "can_accept": can_accept,
    });
    if let (Some(feeding), Some(breeding)) = (feeding, breeding) {
        context["feeding"] = serde_json::to_value(feeding).map_err(|e| e.to_string())?;
        context["breeding"] = serde_json::to_value(breeding).map_err(|e| e.to_string())?;
    }

    // The hash covers the paused offer marker and the theoretical active seat,
    // but not the pending object itself (the established v5 hash contract).
    game.public.active_player = player;
    game.public.players[player].special_ops.a092_offer_round = round;
    let state_hash_before = game.state_hash();
    let id = game.next_decision_id;
    game.next_decision_id = id.checked_add(1).ok_or("decision ID overflow")?;
    let decision = PendingDecision::new(
        id,
        player,
        PendingKind::Custom {
            source_card: "A092".to_owned(),
            payload: serde_json::json!({"type": "adopt_newborn"}),
        },
        state_hash_before,
        context,
    );
    game.pending = Some(decision);
    Ok(())
}

fn answer(payload: &serde_json::Value) -> Result<bool, String> {
    payload
        .get("confirmed")
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| "A092 requires an accept/decline answer".to_string())
}

fn validate_live_offer(game: &Game, pending: &PendingDecision) -> Result<u8, String> {
    if !pending.is_a092_offer()
        || !matches!(&pending.continuation, crate::pending::Continuation::None)
    {
        return Err("invalid A092 pending decision".into());
    }
    let player = pending.player;
    let state = game
        .public
        .players
        .get(player)
        .ok_or("A092 decision names an invalid player")?;
    let round = pending
        .context
        .get("round")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u8::try_from(value).ok())
        .ok_or("A092 decision has no valid round")?;
    let rotation_from = pending
        .context
        .get("rotation_from")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or("A092 decision has no valid rotation anchor")?;
    let can_accept = state.supply.food >= 1;
    if round != game.public.round
        || game.public.active_player != player
        || state.special_ops.a092_offer_round != round
        || state.special_ops.a092_declined_round == round
        || state.special_ops.a092_next_worker_adopted != 0
        || !has_card(game, player)
        || state.newborns == 0
        || game.public.a092_ordinary_placed(player) < game.public.work_quota[player]
        || state.special_ops.a092_adopted_placements
            != state.special_ops.a092_granted_workers
        || pending.context.get("can_accept").and_then(serde_json::Value::as_bool)
            != Some(can_accept)
        || rotation_from >= game.public.players.len()
        || offer_player_from(game, rotation_from, true) != Some(player)
    {
        return Err("stale or illegal A092 offer".into());
    }
    Ok(round)
}

type HarvestPlanPair = (Vec<FeedingPlan>, Vec<BreedingPlan>);

fn stored_plans(pending: &PendingDecision) -> Result<Option<HarvestPlanPair>, String> {
    match (
        pending.context.get("feeding"),
        pending.context.get("breeding"),
    ) {
        (None, None) => Ok(None),
        (Some(feeding), Some(breeding)) => {
            let feeding = serde_json::from_value(feeding.clone()).map_err(|e| e.to_string())?;
            let breeding = serde_json::from_value(breeding.clone()).map_err(|e| e.to_string())?;
            Ok(Some((feeding, breeding)))
        }
        _ => Err("incomplete A092 harvest plans".into()),
    }
}

/// Apply only the A092 state transition. The surrounding pending resolver
/// supplies the whole-game rollback boundary, including for payment failures.
pub(crate) fn apply_resolution(
    game: &mut Game,
    pending: &PendingDecision,
    payload: &serde_json::Value,
) -> Result<(), String> {
    let round = validate_live_offer(game, pending)?;
    let confirmed = answer(payload)?;
    let player_index = pending.player;
    let mut state = game.public.players[player_index].clone();
    if confirmed {
        // All fallible checks and payment happen on the cloned player. The
        // caller restores the entire game if any later resume step fails.
        state.supply.pay(Good::Food, 1)?;
        let granted = state
            .special_ops
            .a092_granted_workers
            .checked_add(1)
            .ok_or("A092 worker grant overflow")?;
        state.special_ops.a092_granted_workers = granted;
        state.special_ops.a092_next_worker_adopted = 1;
        state.special_ops.a092_offer_round = 0;
        state.newborns -= 1;
        state.special_ops.free_action_stables_this_turn = 0;
        state.cookery_lesson_turn = Default::default();
        game.public.players[player_index] = state;
        game.public.returning_home.adopt_newborn(player_index);
        // Harvest choices captured before this answer belong to the old
        // rotation. Acceptance must replan after the adopted action; decline
        // uses the pending payload in `resume` below.
        // This is a new work turn for the adopted worker. Clear the previous
        // turn's free-action metadata just as normal rotation does.
        game.free_actions_this_turn = 0;
        game.card_uses_turn.clear();
    } else {
        state.special_ops.a092_offer_round = 0;
        state.special_ops.a092_declined_round = round;
        game.public.players[player_index] = state;
    }
    Ok(())
}

/// Build the same default plans used by the ordinary one-shot harvest path.
/// This is needed only when a decline reaches an already-full harvest round
/// without a plan supplied by its caller.
fn default_plans(game: &Game) -> Result<(Vec<FeedingPlan>, Vec<BreedingPlan>), String> {
    let policy = SimpleHarvestDetails;
    let mut fields = game.search_clone();
    fields.prepare_pre_harvest()?;
    fields.harvest_fields()?;
    let feeding = (0..fields.public.players.len())
        .map(|id| {
            let observation = fields.observation(id).map_err(|e| e.to_string())?;
            Ok(policy.plan_feeding(&observation))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if feeding.len() != game.public.players.len() {
        return Err("A092 feeding plan count mismatch".into());
    }
    for plan in &feeding {
        plan.validate()?;
    }

    let mut fed = game.search_clone();
    fed.prepare_pre_harvest()?;
    fed.apply_before_harvest_plans(&feeding)?;
    fed.harvest_fields_with_plan(&feeding)?;
    fed.feed_after_fields(&feeding)?;
    let breeding = (0..fed.public.players.len())
        .map(|id| {
            let observation = fed.observation(id).map_err(|e| e.to_string())?;
            Ok(policy.plan_breeding(&observation))
        })
        .collect::<Result<Vec<_>, String>>()?;
    if breeding.len() != fed.public.players.len() {
        return Err("A092 breeding plan count mismatch".into());
    }
    for (player, plan) in fed.public.players.iter().zip(&breeding) {
        let mut preview = player.clone();
        plan.apply(&mut preview)?;
    }
    Ok((feeding, breeding))
}

/// Continue after the answer. Acceptance leaves the adopted worker's turn
/// active; the next ordinary work action places that worker. Decline resumes
/// rotation, or the already-prepared harvest on a full round.
pub(crate) fn resume(
    game: &mut Game,
    pending: &PendingDecision,
    resolution: &PendingResolution,
) -> Result<Transition, String> {
    let PendingResolution::Custom { payload } = resolution else {
        return Err("A092 requires a Custom resolution".into());
    };
    if answer(payload)? {
        return Ok(Transition::Completed);
    }

    let stored = stored_plans(pending)?;
    let (feeding, breeding) = if let Some(plans) = stored {
        (Some(plans.0), Some(plans.1))
    } else if HARVEST_ROUNDS.contains(&game.public.round)
        && game.public.a092_all_workers_placed()
    {
        let (feeding, breeding) = default_plans(game)?;
        (Some(feeding), Some(breeding))
    } else {
        (None, None)
    };
    let rotation_from = pending
        .context
        .get("rotation_from")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or("A092 decision has no valid rotation anchor")?;
    if rotation_from >= game.public.players.len() {
        return Err("A092 decision names an invalid rotation anchor".into());
    }
    // A decline does not take a turn. Resume the rotation from the seat that
    // was active immediately before the offer, not from the offered seat.
    game.public.active_player = rotation_from;
    game.next_worker_or_round(feeding.as_deref(), breeding.as_deref())?;
    Ok(game
        .pending
        .clone()
        .map(|pending| Transition::Paused(Box::new(pending)))
        .unwrap_or(Transition::Completed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_basic_card_set,
        verified_band_a_cards, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, RoundCard, Space, Tile};
    use crate::pending::{PendingDecision, PendingResolution, Transition};
    use serde_json::json;

    fn work(game: &mut Game, space: Space) {
        game.apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .expect("A092 scenario worker placement");
    }

    /// A fresh round with quotas 2 and 5 and seat 0 as start player.
    fn base_game(food: u32) -> Game {
        let mut set = verified_basic_card_set(2).expect("verified two-player set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 9092,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("A092 scenario game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "A092");
        }
        game.cards.undealt.retain(|id| id != "A092");
        game.public.players[0].family = 2;
        game.public.players[1].family = 5;
        game.public.players[0].played_cards.push("A092".to_owned());
        game.public.players[0].supply.food = food;
        game.public.start_player = 0;
        game.start_round().expect("A092 scenario round");
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.work_quota, vec![2, 5]);
        game
    }

    /// After four ordinary placements the state is AB AB, with seat 0
    /// exhausted and seat 1 still having workers.
    fn scenario(food: u32, newborns: u8) -> Game {
        let mut game = base_game(food);
        work(&mut game, Space::Forest);
        work(&mut game, Space::ClayPit);
        work(&mut game, Space::GrainSeeds);
        work(&mut game, Space::ReedBank);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        assert_eq!(game.public.active_player, 1);
        game.public.players[0].family = 2 + newborns;
        game.public.players[0].newborns = newborns;
        game
    }

    /// Move the synthetic fixture to the stage-2 room-growth reveal without
    /// changing the 14-card deck. Direct round starts are setup only; the
    /// separate natural replay test reaches this round through logged actions.
    fn advance_to_room_growth(game: &mut Game) {
        assert_eq!(game.public.round, 2);
        let destination = RoundCard::ALL.len() - 5;
        assert_eq!(game.hidden_round_deck[destination].stage(), 2);
        let index = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::FamilyGrowthWithRoom)
            .expect("room growth in the hidden round deck");
        game.hidden_round_deck.swap(index, destination);
        while game.public.round < 5 {
            game.start_round().expect("advance to room-growth round");
        }
        assert_eq!(game.public.revealed[4], RoundCard::FamilyGrowthWithRoom);
        // A fresh player has two rooms for two people. Add one connected room
        // so the real FamilyGrowthWithRoom action is legal.
        game.public.players[0].farm[1].tile = Tile::Room;
    }

    fn plain_action(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn ledger_newborns_returned(game: &Game, player: usize) -> usize {
        game.public
            .returning_home
            .placements
            .iter()
            .filter(|record| record.owner == player && record.is_newborn)
            .count()
    }

    fn ledger_placement_newborns_at(game: &Game, player: usize, space: Space) -> usize {
        game.public
            .returning_home
            .placements
            .iter()
            .filter(|record| {
                record.owner == player && !record.is_newborn && record.space == space
            })
            .map(|record| usize::from(record.newborns_created))
            .sum()
    }

    fn ledger_workers_returned_from_space(game: &Game, player: usize, space: Space) -> usize {
        game.public
            .returning_home
            .placements
            .iter()
            .filter(|record| record.owner == player && record.space == space)
            .count()
    }

    fn reach_offer(food: u32) -> Game {
        let mut game = scenario(food, 1);
        game.next_worker_or_round(None, None)
            .expect("A092 theoretical-turn offer");
        assert!(game.pending().is_some_and(PendingDecision::is_a092_offer));
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        assert_eq!(game.public.work_quota, vec![2, 5]);
        game
    }

    fn answer(game: &mut Game, confirmed: bool) -> Transition {
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"confirmed": confirmed}),
        })
        .expect("A092 answer resolves")
    }

    #[test]
    fn a092_definition_and_registration_match_the_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "A092");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.effects.is_empty());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "A092")
                .count(),
            1
        );
        assert!(!verified_band_a_cards()
            .iter()
            .any(|card| card.id == "A092"));
        // Like D024, keep the live scenario card out of seeded default deals.
        for players in 2..=4 {
            assert!(card_set_for_game(players, true).definition("A092").is_none());
        }
    }

    #[test]
    fn a092_accept_grants_one_adopted_action_without_changing_quota() {
        let mut game = reach_offer(2);
        let food_before = game.public.players[0].supply.food;
        let transition = answer(&mut game, true);
        assert!(matches!(transition, Transition::Completed));
        assert!(game.pending().is_none());
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.work_quota, vec![2, 5]);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        assert_eq!(game.public.players[0].newborns, 0);
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].supply.food, food_before - 1);
        assert_eq!(game.public.players[0].special_ops.a092_granted_workers, 1);
        assert_eq!(game.public.players[0].special_ops.a092_next_worker_adopted, 1);

        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.workers_placed, vec![3, 2]);
        assert_eq!(game.public.work_quota, vec![2, 5]);
        assert_eq!(game.public.players[0].special_ops.a092_adopted_placements, 1);
        assert_eq!(game.public.players[0].special_ops.a092_next_worker_adopted, 0);
        assert_eq!(game.public.active_player, 1);
        game.validate().expect("valid state after adopted action");
    }

    #[test]
    fn a092_decline_leaves_newborn_and_ends_that_rounds_offer() {
        let mut game = reach_offer(2);
        let food_before = game.public.players[0].supply.food;
        let round = game.public.round;
        let transition = answer(&mut game, false);
        assert!(matches!(transition, Transition::Completed));
        assert!(game.pending().is_none());
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.public.work_quota, vec![2, 5]);
        assert_eq!(game.public.players[0].newborns, 1);
        assert_eq!(game.public.players[0].supply.food, food_before);
        assert_eq!(game.public.players[0].special_ops.a092_declined_round, round);
        assert_eq!(game.public.players[0].special_ops.a092_granted_workers, 0);
        assert_eq!(offer_player(&game), None);

        work(&mut game, Space::Fishing);
        assert_eq!(game.public.workers_placed, vec![2, 3]);
        assert_eq!(game.public.active_player, 1);
        assert!(game.pending().is_none());
    }

    #[test]
    fn a092_unpayable_accept_is_atomic_and_decline_still_works() {
        let mut game = reach_offer(0);
        assert_eq!(game.pending().unwrap().context["can_accept"], false);
        let quota_before = game.public.work_quota.clone();
        let result = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"confirmed": true}),
        });
        assert!(result.is_err());
        assert!(game.pending().is_some_and(PendingDecision::is_a092_offer));
        assert_eq!(game.public.work_quota, quota_before);
        assert_eq!(game.public.players[0].newborns, 1);
        assert_eq!(game.public.players[0].supply.food, 0);
        answer(&mut game, false);
        assert_eq!(game.public.players[0].newborns, 1);
    }

    #[test]
    fn a092_played_after_growth_can_use_the_same_round_newborn() {
        let mut game = base_game(2);
        game.public.players[0].played_cards.retain(|id| id != "A092");
        game.cards.hands[0].push("A092".to_owned());
        game.public.players[0].family = 3;
        game.public.players[0].newborns = 1;
        let hand_len = game.cards.hands[0].len();
        game.apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A092".to_owned(),
            },
        })
        .expect("play A092 after growth in the same round");
        assert!(game.public.players[0].played_cards.contains(&"A092".to_owned()));
        assert_eq!(game.cards.hands[0].len(), hand_len - 1);
        assert!(game.pending().is_none());

        work(&mut game, Space::ClayPit);
        work(&mut game, Space::Forest);
        assert!(game.pending().is_none());
        work(&mut game, Space::ReedBank);
        assert!(game.pending().is_some_and(PendingDecision::is_a092_offer));
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        answer(&mut game, true);
        assert_eq!(game.public.players[0].newborns, 0);
        assert_eq!(game.public.players[0].supply.food, 1);
        assert_eq!(game.public.work_quota, vec![2, 5]);
        assert_eq!(game.public.players[0].special_ops.a092_granted_workers, 1);
    }

    #[test]
    fn a092_web_boundary_pauses_but_headless_apply_declines() {
        let mut web = scenario(2, 1);
        let transition = web
            .apply_web_round_boundary(
                Action {
                    space: Space::Fishing,
                    detail: Detail::None,
                },
                &SimpleHarvestDetails,
            )
            .expect("web A092 boundary");
        assert!(matches!(transition, Transition::Paused(_)));
        assert!(web.pending().is_some_and(PendingDecision::is_a092_offer));
        assert_eq!(web.public.workers_placed, vec![2, 3]);
        answer(&mut web, false);

        let mut headless = scenario(2, 1);
        headless
            .apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("headless A092 default decline");
        assert!(headless.pending().is_none());
        assert_eq!(headless.public.workers_placed, vec![2, 3]);
        assert_eq!(headless.public.active_player, 1);
        assert_eq!(headless.public.players[0].special_ops.a092_declined_round, 2);
        assert_eq!(headless.public.players[0].newborns, 1);
    }

    #[test]
    fn a092_does_not_offer_without_a_newborn() {
        let mut game = scenario(2, 0);
        game.next_worker_or_round(None, None)
            .expect("ordinary rotation without A092 offer");
        assert!(game.pending().is_none());
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.public.work_quota, vec![2, 5]);
    }

    #[test]
    fn a092_does_not_offer_without_the_played_card() {
        let mut game = scenario(2, 1);
        game.public.players[0].played_cards.retain(|id| id != "A092");
        game.next_worker_or_round(None, None)
            .expect("ordinary rotation without A092");
        assert!(game.pending().is_none());
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.public.work_quota, vec![2, 5]);
        assert_eq!(game.public.players[0].newborns, 1);
    }

    #[test]
    fn a092_rejects_unmarked_excess_placement() {
        let mut game = reach_offer(2);
        answer(&mut game, true);
        game.public.players[0].special_ops.a092_next_worker_adopted = 0;
        // Fabricate an excess placement without its adopted marker. The full
        // validator must reject it rather than treating it as an A092 action.
        game.public.workers_placed[0] = 3;
        game.public.players[0].special_ops.a092_adopted_placements = 0;
        assert!(game.validate().is_err());
    }

    #[test]
    fn a092_real_growth_updates_returning_home_without_a_newborn() {
        let mut game = base_game(3);
        advance_to_room_growth(&mut game);
        work(&mut game, Space::FamilyGrowthWithRoom);
        work(&mut game, Space::Forest);
        work(&mut game, Space::ClayPit);
        work(&mut game, Space::ReedBank);

        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.work_quota, vec![2, 5]);
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].newborns, 1);
        assert!(game.pending().is_some_and(PendingDecision::is_a092_offer));
        assert_eq!(ledger_newborns_returned(&game, 0), 1);
        assert_eq!(
            ledger_placement_newborns_at(&game, 0, Space::FamilyGrowthWithRoom),
            1
        );
        let placements_before = game.public.returning_home.placements.len();

        answer(&mut game, true);
        assert_eq!(game.public.players[0].newborns, 0);
        assert_eq!(ledger_newborns_returned(&game, 0), 0);
        assert_eq!(
            ledger_placement_newborns_at(&game, 0, Space::FamilyGrowthWithRoom),
            0
        );
        assert_eq!(
            game.public.returning_home.placements.len(),
            placements_before - 1
        );

        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.round, 5, "the other seat still has workers");
        assert_eq!(game.public.work_quota, vec![2, 5]);
        assert_eq!(game.public.workers_placed, vec![3, 2]);
        assert_eq!(game.public.players[0].special_ops.a092_adopted_placements, 1);
        assert_eq!(ledger_newborns_returned(&game, 0), 0);
        assert_eq!(
            ledger_workers_returned_from_space(&game, 0, Space::DayLaborer),
            1
        );
        assert_eq!(
            game.public.returning_home.placements.len(),
            placements_before
        );
        game.validate().expect("adopted growth remains valid");
    }

    /// Find a natural deal with A092 in seat 0's hand, seat 0 starting, and
    /// room growth in the round-5 slot. The setup below reaches that slot via
    /// ordinary logged actions rather than editing the round deck.
    fn natural_replay_game() -> Game {
        let mut set = verified_basic_card_set(2).expect("verified two-player set");
        set.definitions.push(card_definition());
        let round_five_slot = RoundCard::ALL.len() - 5;
        for seed in 0..4000 {
            let game = Game::with_cards(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
            )
            .expect("seeded A092 game");
            if game.public.start_player == 0
                && game.cards.hands[0].iter().any(|id| id == "A092")
                && game.hidden_round_deck.get(round_five_slot)
                    == Some(&RoundCard::FamilyGrowthWithRoom)
            {
                return game;
            }
        }
        panic!("no natural A092 replay seed found");
    }

    /// Play the four ordinary placements in a two-player round. The first and
    /// third actions belong to seat 0; the middle and last belong to seat 1.
    fn natural_setup_round(game: &mut Game, first: Action, second: Action) {
        for action in [
            first,
            plain_action(Space::ClayPit),
            second,
            plain_action(Space::DayLaborer),
        ] {
            game.apply(action).expect("logged natural A092 setup action");
        }
    }

    #[test]
    fn a092_natural_save_hash_and_logged_replay() {
        let mut game = natural_replay_game();
        assert_eq!(game.public.round, 1);
        natural_setup_round(
            &mut game,
            plain_action(Space::Forest),
            plain_action(Space::ReedBank),
        );
        natural_setup_round(
            &mut game,
            plain_action(Space::Forest),
            plain_action(Space::ReedBank),
        );
        natural_setup_round(
            &mut game,
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            },
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "A092".to_owned(),
                },
            },
        );
        natural_setup_round(
            &mut game,
            plain_action(Space::Fishing),
            plain_action(Space::ReedBank),
        );
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.revealed[4], RoundCard::FamilyGrowthWithRoom);
        assert!(game.public.players[0].played_cards.iter().any(|id| id == "A092"));
        assert!(game.public.players[0].rooms() >= 3);
        assert!(game.public.players[0].supply.food >= 1);

        for space in [
            Space::FamilyGrowthWithRoom,
            Space::Forest,
            Space::DayLaborer,
        ] {
            game.apply_with_decisions(plain_action(space))
                .expect("ordinary round-5 placement before the offer");
        }
        let transition = game
            .apply_with_decisions(plain_action(Space::ClayPit))
            .expect("round-5 placement before the A092 offer");
        assert!(matches!(transition, Transition::Paused(_)));
        assert!(game.pending().is_some_and(PendingDecision::is_a092_offer));
        assert_eq!(game.public.players[0].newborns, 1);
        assert_eq!(game.public.work_quota, vec![2, 2]);

        let saved = game.save_json().expect("save paused A092 offer");
        let mut loaded = Game::load_json(&saved).expect("load paused A092 offer");
        assert_eq!(loaded.public, game.public);
        assert_eq!(loaded.pending(), game.pending());
        assert_eq!(loaded.state_hash(), game.state_hash());

        let resolution = PendingResolution::Custom {
            payload: json!({"confirmed": true}),
        };
        game.resolve_pending_and_resume(resolution.clone())
            .expect("accept natural A092 offer");
        loaded
            .resolve_pending_and_resume(resolution)
            .expect("replay natural A092 answer");
        assert_eq!(loaded.public, game.public);
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(game.public.players[0].newborns, 0);
        assert_eq!(game.public.work_quota, vec![2, 2]);
        assert_eq!(game.public.players[0].special_ops.a092_granted_workers, 1);

        let accepted_save = game.save_json().expect("save accepted A092 grant");
        let mut accepted_loaded = Game::load_json(&accepted_save)
            .expect("load accepted A092 grant and replay its resolution");
        assert_eq!(accepted_loaded.public, game.public);
        assert_eq!(accepted_loaded.state_hash(), game.state_hash());

        let action = plain_action(Space::GrainSeeds);
        game.apply_with_decisions(action.clone())
            .expect("adopted natural worker action");
        accepted_loaded
            .apply_with_decisions(action)
            .expect("adopted action after save/load");
        assert_eq!(accepted_loaded.public, game.public);
        assert_eq!(accepted_loaded.state_hash(), game.state_hash());
        assert_eq!(game.public.round, 6);
        assert_eq!(game.public.players[0].family, 3);

        let replayed = Game::replay_with_cards(
            game.config.clone(),
            (*game.card_set).clone(),
            &game.log.events,
        )
        .expect("replay natural A092 game from its initial deal");
        assert_eq!(replayed.public, game.public);
        assert_eq!(replayed.state_hash(), game.state_hash());
    }
}
