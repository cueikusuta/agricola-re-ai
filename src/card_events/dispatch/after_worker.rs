//! After-worker (`WorkerPlaced` / after-action) event dispatchers.
//! Extracted mechanically from `src/card_events/dispatch.rs` (Issue #3409) with no behavior changes.

use super::*;
use crate::other_player_interrupt_t3_ops::{
    a142_on_reed_bank_taken, a150_performable_options, c151_grants_sow_action, A142Choice,
    OtherPlayerInterruptCardKind,
};

// E148 怠け者 (Lazybones) other-player trigger: when a player other than the
// owner uses an action space holding one of the owner's reserved stables,
// consume that space's reservation immediately (releasing the stable into the
// owner's available supply) and, if the owner has a legal farm site, pause
// for the mandatory free placement. With no legal site the released stable
// simply stays in the owner's unbuilt supply (BGA ruling #136140) and no
// pause occurs. The deck contains a single E148, so at most one owner can
// trigger; the scan nevertheless consumes every triggered reservation it
// passes before returning the first placement decision.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_e148_reserved_stable_trigger(
    card_set: &CardSet,
    actor: usize,
    action_space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    for owner in 0..players.len() {
        if owner == actor {
            continue;
        }
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::LazybonesReserveStables { spaces } = effect else {
                    continue;
                };
                if !spaces.contains(&action_space)
                    || !players[owner].e148_reserved_spaces.contains(&action_space)
                {
                    continue;
                }
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                // Single-use consumption: remove the space from the reserved
                // set immediately, releasing the stable back into the
                // owner's available unbuilt supply.
                players[owner].e148_reserved_spaces.remove(&action_space);
                let valid_sites = crate::engine::free_stable_site_candidates(
                    &players[owner],
                    crate::cards::StablePlacementScope::AnySite,
                );
                if valid_sites.is_empty() {
                    continue;
                }
                // The actor's own After/Interrupt phases have already run by
                // the time this scan fires, so the resume position sits past
                // every actor card: the paused decision's chain position uses
                // the sentinel card_index = actor's played-card count.
                let decision = PendingDecision::new(
                    0,
                    owner,
                    crate::pending::PendingKind::PlaceTriggeredReservedStable {
                        source_card: card_id.clone(),
                        trigger_space: action_space,
                        valid_sites,
                    },
                    String::new(),
                    serde_json::json!({
                        "card": card_id,
                        "card_index": players[actor].played_cards.len(),
                        "effect_index": 0,
                        "phase": "Interrupt",
                    }),
                );
                return Ok(Some(decision));
            }
        }
    }
    Ok(None)
}

pub(crate) fn cord_maker_offer(
    card_set: &CardSet,
    players: &[Player],
    space: Space,
    before: Option<&BTreeMap<Space, u32>>,
) -> Option<PendingDecision> {
    use crate::pending::{GainOption, PendingKind};
    if space != Space::ReedBank {
        return None;
    }
    let reed = *before?.get(&space)?;
    if reed < 2 {
        return None;
    }
    let owner = players.iter().position(|player| {
        player.played_cards.iter().any(|id| {
            card_set.definition(id).is_some_and(|card| {
                card.effects
                    .contains(&CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A142CordMaker,
                    })
            })
        })
    })?;
    let mut options = vec![GainOption {
        good: Good::Grain,
        amount: 1,
    }];
    if players[owner].supply.get(Good::Food) >= 2 {
        options.push(GainOption {
            good: Good::Vegetable,
            amount: 1,
        });
    }
    Some(PendingDecision::new(
        0,
        owner,
        PendingKind::ChooseGain {
            source_card: "A142".into(),
            options,
        },
        String::new(),
        serde_json::json!({"reed_taken": reed, "vegetable_food_cost": 2}),
    ))
}

/// Canonical after-worker optional-tail scan order. The index is the
/// per-placement cursor stored in `PostWorkResume::optional_tail_next`:
/// opening scan `i` stamps `i + 1`, so the resume-side runner
/// (`dispatch_optional_tail_from`) continues at the next unopened scan
/// instead of losing every later owner behind the first `Paused` return.
/// A150 (index 3) runs immediately after C152. Preserve
/// main's existing A154-before-A158 priority when continuing the tail.
const TAIL_E148: u8 = 0;
const TAIL_CORD_MAKER: u8 = 1;
const TAIL_C152: u8 = 2;
const TAIL_A150: u8 = 3;
const TAIL_E095: u8 = 4;
const TAIL_A159: u8 = 5;
const TAIL_A156: u8 = 6;
const TAIL_A154: u8 = 7;
const TAIL_A158: u8 = 8;
/// D149 follows C167; earlier optional-tail slots stay unchanged.
const TAIL_D149: u8 = 10;
const TAIL_A128: u8 = 11;

/// Snapshot the `(seat, card_id)` pairs currently in every played area.
fn capture_optional_tail_eligibility(
    players: &[Player],
) -> crate::pending::OptionalTailEligibility {
    players
        .iter()
        .enumerate()
        .flat_map(|(seat, player)| player.played_cards.iter().map(move |id| (seat, id.clone())))
        .collect()
}

/// Stamp one optional-tail offer for the pause/resume contract: the actor's
/// own After/Interrupt phases already ran, so the resume position sits past
/// every actor card (the sentinel `card_index`), and `optional_tail_next`
/// records the first scan to try after this offer resolves (accepted or
/// declined). Also repairs offers built without a chain position (C152,
/// Cord Maker), whose `(0, 0)` default would re-run the actor's Interrupt
/// phase on resume.
fn stamp_optional_tail(
    decision: &mut PendingDecision,
    actor_played_len: usize,
    next: u8,
    eligible: &crate::pending::OptionalTailEligibility,
) {
    if let Some(ctx) = decision.context.as_object_mut() {
        ctx.insert(
            "card_index".to_string(),
            serde_json::json!(actor_played_len),
        );
        ctx.insert("effect_index".to_string(), serde_json::json!(0));
        ctx.insert("phase".to_string(), serde_json::json!("Interrupt"));
        ctx.insert("optional_tail_next".to_string(), serde_json::json!(next));
        ctx.insert(
            "optional_tail_eligible".to_string(),
            serde_json::json!(eligible),
        );
    }
}

/// C152 人形使い (Puppeteer): when another player uses `Traveling Players`,
/// open the owner's accept/decline decision so the owner may pay that player 1
/// food to immediately play an occupation without paying its occupation cost.
/// Returns `None` when the trigger does not match, no other-player owner holds
/// C152, or the owner cannot afford the food / has no hand occupation playable
/// at fee 0 (the printed optional then resolves without a decision).
#[allow(clippy::too_many_arguments)]
fn dispatch_c152_puppeteer_interrupt(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
) -> Result<Option<PendingDecision>, String> {
    if space != Space::TravelingPlayers {
        return Ok(None);
    }
    for (card_owner, player) in players.iter().enumerate() {
        if card_owner == actor {
            continue;
        }
        let played_cards = player.played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_puppeteer = card.effects.iter().any(|e| {
                matches!(
                    e,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::C152Puppeteer
                )
            });
            if !is_puppeteer {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            // Only open the offer when the owner can actually pay 1 food and
            // has an occupation in hand playable at fee 0; otherwise the
            // optional effect resolves without a decision (printed "may").
            let performable = player.supply.get(Good::Food) >= 1
                && cards.hands.get(card_owner).is_some_and(|hand| {
                    hand.iter().any(|held| {
                        card_set.definition(held).is_some_and(|held_card| {
                            held_card.kind == CardKind::Occupation
                                && crate::cards::can_play_in_context(
                                    card_set,
                                    held_card,
                                    player,
                                    crate::cards::CardPlayContext::with_worker_spaces(
                                        round,
                                        Some(used_spaces),
                                    ),
                                    0,
                                )
                        })
                    })
                });
            if !performable {
                continue;
            }
            let decision = PendingDecision::new(
                0,
                card_owner,
                PendingKind::C152PuppeteerInterrupt {
                    source_card: card_id.clone(),
                    actor_seat: actor,
                },
                String::new(),
                serde_json::json!({ "card": "C152", "actor": actor, "phase": "Interrupt" }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// C167 家畜買い取り人: after another player's Fencing action, open the
/// owner's optional purchase when at least the cheapest animal is affordable.
/// The canonical optional-tail cursor consumes this scan once per placement.
#[allow(clippy::too_many_arguments)]
fn dispatch_c167_cattle_buyer_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    if space != Space::Fencing {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_cattle_buyer = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::C167CattleBuyer
                )
            });
            if !is_cattle_buyer {
                continue;
            }
            // The printed effect is optional. With no food for even one sheep
            // there is no performable purchase and no decision to force.
            if players[owner].supply.get(Good::Food) < 1 {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "c167_cattle_buyer",
                        "actor": actor,
                        "space": space,
                    }),
                },
                String::new(),
                serde_json::json!({"card": card_id, "actor": actor, "phase": "Interrupt"}),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// D149 臨時労働者 (Casual Worker): another player's use of either Quarry
/// (石切り場) lets the owner take 1 food OR build 1 stable without paying
/// wood — an exclusive owner choice — or decline the printed 「できる」.
///
/// The two printed branches are one decision, so this scan opens a single
/// offer instead of one offer per branch. Taking 1 food is always performable,
/// so a live owner always gets the choice; when the farm has no legal stable
/// cell (four stables already committed, or no empty/pasture cell left) the
/// stable branch is not offered and resolution rejects it.
///
/// Owners are scanned clockwise from the actor, like the other cross-player
/// interrupts, and the actor's own Quarry use never fires their own card.
fn dispatch_d149_casual_worker_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    if !matches!(space, Space::WesternQuarry | Space::EasternQuarry) {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_casual_worker = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::D149CasualWorker
                )
            });
            if !is_casual_worker {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "d149_casual_worker",
                        "actor": actor,
                        "space": space,
                    }),
                },
                String::new(),
                serde_json::json!({"card": card_id, "actor": actor, "phase": "Interrupt"}),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// A150 舞台の裏方 (Stagehand): when another player uses `Traveling Players`,
/// open the owner's branch choice (Build Fences / Build Stables / Build Rooms
/// / decline). Returns `None` when the trigger does not match, no
/// other-player owner holds A150, or the owner cannot currently perform any
/// printed branch (the printed "may" then resolves without a decision).
/// Owners are scanned clockwise from the acting seat, mirroring the A159
/// joiner scan; accepting a branch spawns that ordinary action's own pending
/// decision in `apply_a150_stagehand_offer`.
#[allow(clippy::too_many_arguments)]
fn dispatch_a150_stagehand_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    round: u8,
) -> Result<Option<PendingDecision>, String> {
    if space != Space::TravelingPlayers {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_stagehand = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::A150Stagehand
                )
            });
            if !is_stagehand {
                continue;
            }
            let options = a150_performable_options(&players[owner], card_set, round);
            if options.is_empty() {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "a150_stagehand",
                        "actor": actor,
                        "space": space,
                        "options": options,
                    }),
                },
                String::new(),
                serde_json::json!({
                    "card": card_id,
                    // The actor's own After/Interrupt phases already ran, so
                    // the resume position sits past every actor card (the E148
                    // sentinel: card_index = the actor's played-card count).
                    "card_index": players[actor].played_cards.len(),
                    "effect_index": 0,
                    "phase": "Interrupt",
                }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

// Pay immediate Pig Market, woodland, A142 Reed Bank, and A160 Traveling
// Players rewards before the actor can pause. The resume path only continues
// that actor's effects, not a second seat scan. All other cross-seat effects
// keep their original timing.
#[allow(clippy::too_many_arguments)]
fn dispatch_after_worker_any_player(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    trigger: &PhaseTriggerData,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    immediate_only: bool,
    defer_cord_maker: bool,
    round: u8,
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    card_uses_game: &mut BTreeMap<String, u32>,
) -> Result<(), String> {
    // For each player (as card owner), check played cards for cross-player worker
    // effects, including A142's Reed Bank threshold reaction. Use index-based loops
    // to avoid borrow checker issues with mutable access.
    for card_owner in 0..players.len() {
        let played_cards = players[card_owner].played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let is_immediate = matches!(
                    effect,
                    CardEffect::AfterAnyWorkerPigMarketGain { .. }
                        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
                        | CardEffect::AfterAnyWorkerQuarryGain { .. }
                        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
                        | CardEffect::AfterOtherPlayerWorkerGain {
                            space: Space::Forest,
                            ..
                        }
                        | CardEffect::OtherPlayerInterruptCard {
                            kind: OtherPlayerInterruptCardKind::A142CordMaker,
                        }
                        | CardEffect::OtherPlayerInterruptCard {
                            kind: OtherPlayerInterruptCardKind::A160LutePlayer,
                        }
                );
                if immediate_only != is_immediate {
                    continue;
                }
                let effect_space = match effect {
                    CardEffect::AfterAnyWorkerPigMarketGain { .. }
                    | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. } => Space::PigMarket,
                    CardEffect::AfterAnyWorkerQuarryGain { min_taken, .. } => {
                        // The quarry pays out its whole pile, so the
                        // pre-placement snapshot is the amount taken.
                        let stone_taken = previous_accumulations
                            .and_then(|before| before.get(&space))
                            .copied()
                            .unwrap_or(0);
                        if !matches!(space, Space::WesternQuarry | Space::EasternQuarry)
                            || stone_taken < *min_taken
                        {
                            continue;
                        }
                        space
                    }
                    CardEffect::AfterAnyWorkerGain { space, .. } => *space,
                    CardEffect::AfterAnyWorkerBonusPoints { space, .. } => *space,
                    CardEffect::AfterAnyWorkerOthersGain { space, .. } => *space,
                    CardEffect::AfterAnyWorkerGainByCountIfNotActor { space, .. } => *space,
                    CardEffect::AfterAnyWorkerWoodlandPairGain { .. } => {
                        let other = match space {
                            Space::Grove => Space::Forest,
                            Space::Forest => Space::Grove,
                            _ => continue,
                        };
                        if trigger.used_spaces.contains(&space)
                            || !trigger.used_spaces.contains(&other)
                        {
                            continue;
                        }
                        space
                    }
                    CardEffect::AfterOtherPlayerWorkerGain { space, .. } => {
                        if card_owner == actor && players.len() > 1 {
                            continue;
                        }
                        *space
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A142CordMaker,
                    } => {
                        let reed_taken = previous_accumulations
                            .and_then(|before| before.get(&Space::ReedBank))
                            .copied()
                            .unwrap_or(0);
                        if space != Space::ReedBank || reed_taken < 2 {
                            continue;
                        }
                        Space::ReedBank
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::C151SowInstructor,
                    } => Space::GrainUtilization,
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A160LutePlayer,
                    } => {
                        // A160 リュート奏者 (Lute Player) fires only on
                        // another player's use of the accumulation space
                        // 小劇場 (printed: ほかのプレイヤーが…使うたびに); the
                        // owner's own use grants nothing.
                        if card_owner == actor {
                            continue;
                        }
                        Space::TravelingPlayers
                    }
                    _ => continue,
                };

                // Check condition: space matches and event is WorkerPlaced
                if effect_space != space || trigger.site != EventKind::WorkerPlaced {
                    continue;
                }

                // Consume event budget
                consume_budget(event_budget)?;

                // Check card use limit
                let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, &card_id, EventKind::WorkerPlaced, limit)?;

                // Apply effect based on variant
                match effect {
                    CardEffect::AfterAnyWorkerGain { good, amount, .. }
                    | CardEffect::AfterOtherPlayerWorkerGain { good, amount, .. }
                    | CardEffect::AfterAnyWorkerWoodlandPairGain { good, amount }
                    | CardEffect::AfterAnyWorkerPigMarketGain { good, amount }
                    | CardEffect::AfterAnyWorkerQuarryGain { good, amount, .. } => {
                        // Grant to card owner
                        let p = &mut players[card_owner];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                        if *good == Good::Grain {
                            settle_grain_receipt(
                                p,
                                card_accumulations,
                                card_uses_game,
                                round,
                                *amount,
                                crate::trigger_phase::GainSource::CardEffect,
                            )?;
                        }
                    }
                    CardEffect::AfterAnyWorkerBonusPoints { amount, .. } => {
                        // D134 牡蠣食べ (Oyster Eater): 1 bonus point per use
                        // of the printed space by ANY player, credited to the
                        // owner on `bonus_points` (counted in final scoring),
                        // NOT `card_points`: `card_points` must always equal
                        // the printed-points sum of played cards
                        // (`validate_card_points`), so mid-game grants live
                        // on `bonus_points` (the B132 pattern). The printed
                        // companion duty (skip the next person placement this
                        // round, place that person on a later turn) is NOT
                        // resolved here: the live work phase never consults a
                        // deferral, so it stays open in
                        // data/bga-card-specs/D134.json unresolved_fields.
                        let owner = &mut players[card_owner];
                        owner.bonus_points = owner
                            .bonus_points
                            .checked_add(i32::try_from(*amount).unwrap_or(i32::MAX))
                            .ok_or("bonus point overflow")?;
                        if card_id == "D134" {
                            owner.special_ops.d134_skip_next_placements = owner
                                .special_ops
                                .d134_skip_next_placements
                                .saturating_add(1);
                        }
                    }
                    CardEffect::AfterAnyWorkerPigMarketGainAnimal { animal, amount } => {
                        let owner = &mut players[card_owner];
                        let before = owner.farmyard_goods_count().1;
                        let plan = auto_animal_plan(owner, *animal, *amount);
                        crate::engine::place_animals(owner, &plan, *amount, &card_set.definitions)
                            .map_err(|e| format!("pig market animal gain failed: {e}"))?;
                        // The acting player's ordinary worker receipt already
                        // accounts for their own acquisition. The non-acting
                        // C164 owner needs the actual physical placement here;
                        // a discarded, cooked or card-local sheep is not placed
                        // on the farmyard and cannot trigger B140.
                        if card_owner != actor {
                            let placed = owner.farmyard_goods_count().1.saturating_sub(before);
                            owner.work_phase_farmyard_goods_placed = owner
                                .work_phase_farmyard_goods_placed
                                .saturating_add(placed);
                        }
                        crate::card_events::award_animal_acquisition_bonuses(card_set, owner)?;
                    }
                    CardEffect::AfterAnyWorkerOthersGain { good, amount, .. } => {
                        // Grant to all players EXCEPT card owner
                        handle_after_any_worker_others_gain(
                            players,
                            card_owner,
                            &effect_space,
                            good,
                            *amount,
                            trigger,
                        )?;
                        if *good == Good::Grain {
                            for (seat, recipient) in players.iter_mut().enumerate() {
                                if seat != card_owner {
                                    settle_grain_receipt(
                                        recipient,
                                        card_accumulations,
                                        card_uses_game,
                                        round,
                                        *amount,
                                        crate::trigger_phase::GainSource::CardEffect,
                                    )?;
                                }
                            }
                        }
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A142CordMaker,
                    } => {
                        // Interactive games offer the choice at FinishPlacement,
                        // even when the actor's own effects pause first.
                        if defer_cord_maker {
                            continue;
                        }
                        let owner = &mut players[card_owner];
                        let choice = if owner.supply.get(Good::Food) >= 2 {
                            A142Choice::BuyVegetableForTwoFood
                        } else {
                            A142Choice::GainGrain
                        };
                        let reed = previous_accumulations
                            .and_then(|before| before.get(&space))
                            .copied()
                            .unwrap_or(0);
                        a142_on_reed_bank_taken(owner, space, reed, choice)?;
                        if choice == A142Choice::GainGrain {
                            settle_grain_receipt(
                                owner,
                                card_accumulations,
                                card_uses_game,
                                round,
                                1,
                                crate::trigger_phase::GainSource::CardEffect,
                            )?;
                        }
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A160LutePlayer,
                    } => {
                        // A160 リュート奏者 (Lute Player): the mandatory 1 food
                        // + 1 wood first, then the printed optional purchase
                        // ("その後すぐに食料2で野菜1（だけ）を購入できる") resolved
                        // by the same deterministic policy as A142: buy the
                        // single vegetable exactly when 2 food is affordable
                        // after the gain.
                        let owner = &mut players[card_owner];
                        let food = owner
                            .supply
                            .get(Good::Food)
                            .checked_add(1)
                            .ok_or("resource overflow")?;
                        owner.supply.set(Good::Food, food);
                        let wood = owner
                            .supply
                            .get(Good::Wood)
                            .checked_add(1)
                            .ok_or("resource overflow")?;
                        owner.supply.set(Good::Wood, wood);
                        if owner.supply.get(Good::Food) >= 2 {
                            owner.supply.pay(Good::Food, 2)?;
                            let vegetables = owner
                                .supply
                                .get(Good::Vegetable)
                                .checked_add(1)
                                .ok_or("resource overflow")?;
                            owner.supply.set(Good::Vegetable, vegetables);
                        }
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::C151SowInstructor,
                    } => {
                        // C151 種まきの指導者 (Sowing Director): every time after
                        // another player uses `GrainUtilization`, the owner earns a
                        // Sow action. Effect basis: the card's printed effect
                        // ("after another player uses Grain Utilization, gain a Sow
                        // action each time") cross-checked on the BGA card page
                        // https://agricola.cloudfree.jp/?p=2938 and the English
                        // list https://agricola.cloudfree.jp/cardlist_en/ (both
                        // checked 2026-11-14, per data/bga-card-specs/C151.json).
                        //
                        // Take in from the printed effect / BGA: trigger is
                        // "another player's" GrainUtilization use, one grant per
                        // use, permanent, target = owner, grant = Sow action.
                        // `c151_grants_sow_action` encodes exactly
                        // `actor != owner && space == GrainUtilization`, so
                        // self-use never fires and only GrainUtilization matches
                        // the effect_space resolution above (other spaces fall
                        // out before this arm).
                        //
                        // Do not take in here: player-count gating (4 players
                        // only) is a card-pool eligibility concern
                        // (C151 spec `eligibility.4 == yes`), not part of this
                        // trigger vocabulary; the trigger itself is
                        // player-count-agnostic and is gated by card
                        // registration/eligibility elsewhere. Consuming the
                        // earned Sow action is the companion C151 card task and
                        // is intentionally not wired here. The one-grant-per-use
                        // plus self-exclusion pattern mirrors the existing
                        // `other_player_only` vocabulary (e.g. A160 Lute Player).
                        if c151_grants_sow_action(actor, card_owner, space) {
                            let owner = &mut players[card_owner];
                            owner.granted_sow_actions = owner.granted_sow_actions.saturating_add(1);
                            if crate::engine::can_sow(owner) {
                                owner.granted_actions.push(crate::model::GrantedAction {
                                    kind: "sow".to_string(),
                                    source_card: "C151".to_string(),
                                });
                            }
                        }
                    }
                    CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                        base_good,
                        base_amount,
                        extra_3p_good,
                        extra_3p_amount,
                        extra_4p_good,
                        extra_4p_amount,
                        ..
                    } => {
                        // Grant to the card owner unless they are the actor,
                        // plus the player-count dependent extra (3p vs 4p).
                        handle_after_any_worker_gain_by_count_if_not_actor(
                            players,
                            actor,
                            card_owner,
                            &effect_space,
                            base_good,
                            *base_amount,
                            extra_3p_good,
                            *extra_3p_amount,
                            extra_4p_good,
                            *extra_4p_amount,
                            trigger,
                        )?;
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    Ok(())
}

/// The non-immediate all-owner scan runs exactly once after the actor's
/// After phase completes and before its Interrupt phase begins. A pause
/// inside After defers this tail to the existing PostWork continuation.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_after_worker_cross_player_tail(
    card_set: &CardSet,
    player: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    trigger: &PhaseTriggerData,
    previous_accumulations: Option<&BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&BTreeMap<Space, u32>>,
    defer_cord_maker: bool,
    round: u8,
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<(), String> {
    // Cross-player worker effects scan ALL players' cards (not just the
    // actor's), including A142's any-player Reed Bank trigger. We do this after
    // the actor's own effects so ChooseTriggerOrder pause only applies to the
    // active player's effects.
    dispatch_after_worker_any_player(
        card_set,
        player,
        space,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        trigger,
        previous_accumulations,
        false,
        defer_cord_maker,
        round,
        card_accumulations,
        card_uses_game,
    )?;

    // C081 資源拠点: resolve AfterAnyTakeGainFromCardStack for all owners
    // (see dispatch_after_any_take_card_stacks). Same position as the
    // cross-player scan — before the Interrupt phase.
    dispatch_after_any_take_card_stacks(
        card_set,
        space,
        previous_accumulations,
        players,
        card_stacks,
        event_budget,
    )?;

    // C163 素材運び: any-player accumulation take threshold tiers.
    dispatch_after_any_take_accumulation_count_gain(
        card_set,
        space,
        previous_accumulations,
        previous_animal_accumulations,
        players,
        event_budget,
    )?;

    Ok(())
}

/// C081 資源拠点 (Material Hub): resolve `AfterAnyTakeGainFromCardStack`
/// effects for ALL players. Called from the after-worker dispatcher right
/// after the cross-player scan, in the same position relative to this
/// action's chain (before the Interrupt phase): an Interrupt pause can
/// neither skip nor replay it. An After-phase pause defers this pass to
/// PostWork resumption after all actor After effects have completed.
///
/// Whenever ANY player's worker action (the owner included) takes at least
/// the threshold of a good, the owner takes 1 matching token from the
/// card's own multiset — the gain comes out of the card's limited markers,
/// so an exhausted kind grants nothing.
///
/// The taken amount is read from the used accumulation space's PRE-placement
/// pile (`previous_accumulations`): an accumulation space pays out its whole
/// pile, so the pre-count equals the amount the action took — the same
/// measurement the A146/B162/D140/D143/D146/E055 family
/// (`AfterWorkerAccumulationCountGain`) applies. One worker action uses one
/// space, so at most one kind can qualify per action, and gains a card
/// grants during the same action (D143-style rewards, harvest yields) are
/// not 「取る」 and never count. The printed board reaches the wood 5 /
/// clay 4 / reed 3 / stone 3 thresholds only through these take-alls
/// (docs/bga-card-effect-vocabulary.md `after_take_from_accumulation`,
/// `snapshot=before_event`; `trigger_phase.rs` `min_stock_before_take`).
fn dispatch_after_any_take_card_stacks(
    card_set: &CardSet,
    space: Space,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    players: &mut [Player],
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    event_budget: &mut u32,
) -> Result<(), String> {
    // No pre-action snapshot on this dispatch path: fail closed, grant nothing.
    let Some(previous_accumulations) = previous_accumulations else {
        return Ok(());
    };
    // Only the space the actor just used can have been taken from, and only
    // accumulation spaces pay out a takeable pile.
    let Some(&pre_count) = previous_accumulations.get(&space) else {
        return Ok(());
    };
    // C081 watches building materials only; animal markets never qualify.
    let Some(crate::space_accum::SpaceAccumKind::Good(good)) =
        crate::space_accum::space_accum_kind(space)
    else {
        return Ok(());
    };
    for (owner, player) in players.iter_mut().enumerate() {
        let played_cards = player.played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AfterAnyTakeGainFromCardStack { thresholds } = effect else {
                    continue;
                };
                let Some(threshold) = thresholds.get(&good) else {
                    continue;
                };
                if pre_count < *threshold {
                    continue;
                }
                let key = crate::card_stack::CardStackKey {
                    player: owner,
                    card_id: card_id.clone(),
                };
                let Some(stack) = card_stacks.get_mut(&key) else {
                    continue;
                };
                if stack.mode() != crate::card_stack::CardStackMode::Multiset {
                    continue; // fail closed on a foreign stack mode
                }
                let token = crate::card_stack::CardStackToken::Good(good);
                let removed = stack.remove(&token, 1).unwrap_or(0);
                if removed == 0 {
                    continue; // the card holds no marker of that kind
                }
                // The state validator requires non-empty registry
                // entries: taking the last token removes the entry.
                if stack.is_empty() {
                    card_stacks.remove(&key);
                }
                player.supply.gain(good, 1);
                consume_budget(event_budget)?;
            }
        }
    }
    Ok(())
}

/// C163 素材運び (Material Deliveryman): resolve
/// `AfterAnyTakeAccumulationCountGain` for ALL owners in the same after-worker
/// slot as the C081 scan (before the Interrupt phase). Whenever ANY player
/// (the owner included) takes at least the threshold number of goods from an
/// accumulation space, the card owner gains the matching tier's goods from the
/// general supply. Only the single highest matching row pays.
///
/// 'Goods' includes building resources, food and animals
/// (`docs/bga-card-effect-vocabulary.md` `after_take_from_accumulation`,
/// `snapshot=before_event`). The taken amount is the used accumulation space's
/// PRE-placement pile: an accumulation space pays out everything, so the
/// pre-count equals the amount taken. Animal markets read
/// `previous_animal_accumulations`; goods spaces read `previous_accumulations`.
/// A dispatch path without the matching snapshot fails closed.
fn dispatch_after_any_take_accumulation_count_gain(
    card_set: &CardSet,
    space: Space,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    players: &mut [Player],
    event_budget: &mut u32,
) -> Result<(), String> {
    let Some(kind) = crate::space_accum::space_accum_kind(space) else {
        return Ok(());
    };
    let pre_count = match kind {
        crate::space_accum::SpaceAccumKind::Animal(_) => {
            previous_animal_accumulations.and_then(|before| before.get(&space).copied())
        }
        crate::space_accum::SpaceAccumKind::Good(_) => {
            previous_accumulations.and_then(|before| before.get(&space).copied())
        }
    };
    let Some(pre_count) = pre_count else {
        return Ok(());
    };
    for player in players.iter_mut() {
        let played_cards = player.played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AfterAnyTakeAccumulationCountGain { tiers } = effect else {
                    continue;
                };
                let Some((_, gains)) = tiers.iter().find(|(min, _)| pre_count >= *min) else {
                    continue;
                };
                for (good, amount) in gains {
                    player.supply.gain(*good, *amount);
                }
                consume_budget(event_budget)?;
            }
        }
    }
    Ok(())
}

/// Dispatch AfterWorker phase for a completed worker action.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_worker(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    // Public space accumulations (space -> amount) as they stand after the
    // core action resolved, threaded read-write: A140 ショベル運搬人 reads the
    // OTHER clay accumulation and B017 森林鋤 returns the paid wood to the used
    // space. Runtime-only borrow: the dispatcher never serializes it.
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    // Public animal-market accumulations (space -> standing animals) as they
    // stand after the core action resolved; the pig/sheep/cattle ledger kept
    // separately from `accumulations` because animals are not goods. Threaded
    // read-only for animal-accumulation conditions (A052 手投げ斧 reads the
    // pig_market count). Runtime-only borrow: never mutated or serialized.
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    // Public mirror of `delayed_well` (PR #265 Finding A: `delayed_well` is
    // the private source of truth, `PublicState::well_food_schedule` its
    // public mirror). Handlers that schedule well food (B047/B060) write BOTH
    // maps; the dispatcher forwards this into `DispatchContext`.
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
) -> Result<Transition, String> {
    dispatch_after_worker_with_previous(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        None,
        None,
        None,
        0,
        Vec::new(),
    )
}

// Same as [`dispatch_after_worker`] but threads the pre-action player state
// through `PhaseTriggerData::previous_player`. The engine needs this for
// effects that measure what THIS worker action changed (A068 counts the
// fences built by the action, not the standing fence total).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_previous(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    // t_45273004: `revealed[i]` is the round card revealed in round i+1,
    // threaded from `public.revealed` so the round-card identity
    // predicates (B112 pre-harvest card, D144 round-4 card) compare the
    // real shuffle instead of an empty list.
    revealed_round_cards: Vec<crate::model::RoundCard>,
) -> Result<Transition, String> {
    let player_count = players.len();
    dispatch_after_worker_with_board_context(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        &[],
        player_count,
        false,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        revealed_round_cards,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_accumulations(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
) -> Result<Transition, String> {
    let player_count = players.len();
    dispatch_after_worker_with_board_context_and_accumulations(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        &[],
        player_count,
        false,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        None,
        None,
        None,
        0,
        false,
        Vec::new(),
        // Wrapper without registry access: this sow-filtered entry point can
        // never carry an AfterAnyTakeGainFromCardStack effect, so an empty
        // registry is semantically exact here.
        &mut crate::card_stack::CardStackRegistry::new(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_context(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    used_by_player: &[std::collections::BTreeSet<Space>],
    player_count: usize,
    additional_enabled: bool,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    revealed_round_cards: Vec<crate::model::RoundCard>,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_after_worker_with_board_context_and_accumulations(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        used_by_player,
        player_count,
        additional_enabled,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        false,
        revealed_round_cards,
        // Wrapper without registry access: callers needing the real on-card
        // stacks (the engine's after-worker hook) dispatch the registry-aware
        // innermost function directly.
        &mut crate::card_stack::CardStackRegistry::new(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_context_and_accumulations(
    card_set: &CardSet,
    player: usize,
    space: Space,
    worker_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    used_by_player: &[std::collections::BTreeSet<Space>],
    player_count: usize,
    additional_enabled: bool,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    all_accumulated_animals_accommodated: bool,
    revealed_round_cards: Vec<crate::model::RoundCard>,
    // C081 資源拠点: the on-card multiset registry (`PublicState::card_stacks`),
    // threaded read-write through to the board-spaces dispatch so the
    // dedicated after-worker scan can move a marker from the played card to
    // its owner. Outer wrapper entry points that cannot reach the registry
    // pass an empty one (the sow-filtered sets and test fixtures carry no
    // `AfterAnyTakeGainFromCardStack` effect, so an empty registry is
    // semantically exact there).
    card_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<Transition, String> {
    let mut animal_acc = animal_accumulations.clone();
    let mut space_extra_goods = BTreeMap::new();
    dispatch_after_worker_with_board_spaces_and_accumulations(
        card_set,
        player,
        space,
        worker_detail,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        used_by_player,
        None,
        player_count,
        additional_enabled,
        accumulations,
        &mut animal_acc,
        &mut space_extra_goods,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        all_accumulated_animals_accommodated,
        false,
        revealed_round_cards,
        card_stacks,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_spaces_and_accumulations(
    card_set: &CardSet,
    player: usize,
    space: Space,
    worker_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    used_by_player: &[std::collections::BTreeSet<Space>],
    round_history: Option<&crate::worker_relocation::RoundPlacementHistory>,
    player_count: usize,
    additional_enabled: bool,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &mut std::collections::BTreeMap<Space, u32>,
    space_extra_goods: &mut BTreeMap<Space, BTreeMap<Good, u32>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    all_accumulated_animals_accommodated: bool,
    worker_is_last: bool,
    revealed_round_cards: Vec<crate::model::RoundCard>,
    // C081 資源拠点: the on-card multiset registry, threaded read-write so
    // the dedicated after-worker scan can move a marker from the played card
    // to its owner.
    card_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<Transition, String> {
    dispatch_after_worker_with_board_spaces_and_accumulations_from(
        card_set,
        player,
        space,
        worker_detail,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        used_by_player,
        round_history,
        player_count,
        additional_enabled,
        accumulations,
        animal_accumulations,
        space_extra_goods,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        all_accumulated_animals_accommodated,
        worker_is_last,
        revealed_round_cards,
        card_stacks,
        None,
    )
}

/// Resume an already-started AfterWorker scan strictly after an actual
/// paused effect. Ordinary callers keep the original entry point.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_after_worker_with_board_spaces_and_accumulations_from(
    card_set: &CardSet,
    player: usize,
    space: Space,
    worker_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    used_by_player: &[std::collections::BTreeSet<Space>],
    round_history: Option<&crate::worker_relocation::RoundPlacementHistory>,
    player_count: usize,
    additional_enabled: bool,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &mut std::collections::BTreeMap<Space, u32>,
    space_extra_goods: &mut BTreeMap<Space, BTreeMap<Good, u32>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    all_accumulated_animals_accommodated: bool,
    worker_is_last: bool,
    revealed_round_cards: Vec<crate::model::RoundCard>,
    // C081 資源拠点: the on-card multiset registry, threaded read-write so
    // the dedicated after-worker scan can move a marker from the played card
    // to its owner.
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    resume_after: Option<crate::pending::ChainPosition>,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues.
    // E131 reads a runtime owner-history snapshot; the actual players and their
    // saved history are not changed before the placement commit.
    let mut all_players = players.to_vec();
    let owner_history_available = crate::card_events::set_e131_owner_history_snapshot(
        &mut all_players,
        used_by_player,
        round_history,
        player,
        Some(space),
        worker_ordinal,
    );
    let animal_accumulations_snapshot = animal_accumulations.clone();
    let (sow_detail, worker_gain) = match worker_detail {
        Some(Detail::DayLaborerGain(good)) => (None, Some(good)),
        other => (other, None),
    };

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards,
        c066_take_food_instead: false,
        sow_detail: sow_detail.clone(),
        worker_gain,
        all_accumulated_animals_accommodated,
        // This predicate is consumed only by E131. Missing owner history
        // suppresses the offer instead of falling back to the global set.
        worker_is_last: worker_is_last && owner_history_available,
        d074_wood_paid: players[player].special_ops.d074_wood_paid_this_turn,
        d074_qualifying: players[player].special_ops.d074_qualifying_this_turn,
    };

    if resume_after.is_none()
        && matches!(
            space,
            Space::PigMarket
                | Space::Forest
                | Space::Grove
                | Space::ReedBank
                | Space::TravelingPlayers
                | Space::WesternQuarry
                | Space::EasternQuarry
        )
    {
        dispatch_after_worker_any_player(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
            &trigger,
            previous_accumulations,
            true,
            allow_choose_trigger_order_pause,
            round,
            card_accumulations,
            card_uses_game,
        )?;
    }

    // AfterWorkerGain and AfterWorkerGainIfUsed are After phase.
    // (ChooseTriggerOrder, Issue #270) must reach the engine so it can build
    // the PostWork continuation — propagate instead of discarding.
    let _player_count = players.len();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
        well_food_schedule: Some(well_food_schedule),
        animal_accumulations: Some(&animal_accumulations_snapshot),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        animal_accumulations_mut: Some(animal_accumulations),
        space_extra_goods: Some(space_extra_goods),
        card_stacks: Some(&*card_stacks),
        player_count,
    };
    let after_result = if let Some(after) = resume_after {
        let played_cards = ctx.player.played_cards.clone();
        resolve_phase_from(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &played_cards,
            Some(after),
            &all_players,
            allow_choose_trigger_order_pause,
        )?
    } else {
        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            allow_choose_trigger_order_pause,
        )?
    };
    if let Transition::Paused(p) = after_result {
        return Ok(Transition::Paused(p));
    }

    dispatch_after_worker_cross_player_tail(
        card_set,
        player,
        space,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        &trigger,
        previous_accumulations,
        previous_animal_accumulations,
        allow_choose_trigger_order_pause,
        round,
        card_accumulations,
        card_uses_game,
        card_stacks,
    )?;

    // C117 補助作業員 (Legworker): after the worker is placed, if the owner
    // already had orthogonal_adjacent_wood before this placement began and the
    // newly used space is orthogonally adjacent to another space where the
    // owner already has a worker this round, gain 1 wood (once per placement).
    // Uses the existing BoardLayout::revised_2016 coordinates so revealed round
    // cards and base/round-card seams are checked without introducing a new
    // shared geometry model; board_geometry/V11 remain unresolved holds.
    // Runs before Interrupt so an Interrupt pause cannot drop the gain.
    let _ = additional_enabled;
    let c117_was_active = match trigger.previous_player.as_ref() {
        Some(prev) => prev.orthogonal_adjacent_wood,
        None => true,
    };
    if players[player].orthogonal_adjacent_wood && c117_was_active {
        if let Some(player_used) = used_by_player.get(player) {
            let revealed_spaces: Vec<Space> = trigger
                .revealed_round_cards
                .iter()
                .copied()
                .map(Space::from)
                .collect();
            let layout = crate::harvest_window_and_adjacency::BoardLayout::revised_2016(
                player_count,
                &revealed_spaces,
            );
            let has_adjacent_own_worker = layout
                .adjacent_spaces(
                    space,
                    crate::harvest_window_and_adjacency::AdjacencyAxis::Orthogonal,
                )
                .into_iter()
                .any(|neighbor| player_used.contains(&neighbor));
            if has_adjacent_own_worker {
                players[player].supply.gain(Good::Wood, 1);
            }
        }
    }

    // Recreate ctx for Interrupt phase (re-borrow the mutables)
    let _player_count = players.len();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
        well_food_schedule: Some(well_food_schedule),
        animal_accumulations: Some(&animal_accumulations_snapshot),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        animal_accumulations_mut: Some(animal_accumulations),
        space_extra_goods: Some(space_extra_goods),
        card_stacks: Some(&*card_stacks),
        player_count,
    };

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail,
        worker_gain,
        all_accumulated_animals_accommodated,
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
    };
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    let interrupt_result = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )?;

    // Freeze trigger-time eligibility for every optional-tail scan below:
    // cards entering a played area during this placement's interrupts
    // (e.g. played for free by an accepted C152) must not retroactively
    // fire on the placement that was already in progress.
    let tail_eligible = capture_optional_tail_eligibility(players);

    // E148: other-player reserved-stable trigger, after the actor's own
    // After/Interrupt phases (skipped while the actor's chain is paused).
    if matches!(interrupt_result, Transition::Completed) {
        if let Some(decision) = dispatch_e148_reserved_stable_trigger(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            let mut decision = decision;
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_E148 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    if allow_choose_trigger_order_pause && matches!(interrupt_result, Transition::Completed) {
        if let Some(mut offer) = cord_maker_offer(card_set, players, space, previous_accumulations)
        {
            stamp_optional_tail(
                &mut offer,
                players[player].played_cards.len(),
                TAIL_CORD_MAKER + 1,
                &tail_eligible,
            );
            *pending = Some(offer.clone());
            return Ok(Transition::Paused(Box::new(offer)));
        }
    }

    // C152 人形使い: when another player uses Traveling Players, the owner may
    // pay them 1 food to immediately play an occupation without paying its
    // occupation cost. Open the owner's accept/decline decision here (after the
    // actor's own chain completed), mirroring the E148 reserved-stable and
    // Cord-Maker scans. The trigger fires on `space == TravelingPlayers` with
    // `card_owner != actor`; affordability and a playable hand occupation are
    // gated before opening the offer so the printed optional never forces a
    // decision the owner cannot act on.
    if matches!(interrupt_result, Transition::Completed) && space == Space::TravelingPlayers {
        if let Some(decision) = dispatch_c152_puppeteer_interrupt(
            card_set,
            player,
            space,
            cards,
            players,
            event_budget,
            card_uses,
            card_use_limits,
            round,
            used_spaces,
        )? {
            let mut decision = decision;
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_C152 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    if matches!(interrupt_result, Transition::Completed) && space == Space::TravelingPlayers {
        if let Some(mut decision) = dispatch_a150_stagehand_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
            round,
        )? {
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_A150 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    if matches!(interrupt_result, Transition::Completed)
        && space == Space::GrainSeeds
        && pending.is_none()
    {
        if let Some(mut decision) = crate::card_events::e095_miller_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            // Replay must skip the same optional actor decisions (e.g. E115)
            // that headless dispatch bypassed before reaching Miller.
            if !allow_choose_trigger_order_pause {
                decision.context[BYPASSED_TRIGGER_ORDER] = serde_json::Value::Bool(true);
            }
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_E095 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }
    // A159 海の指物師 (Joiner of the Sea): another player's Fishing / Reed Bank
    // use lets the owner hand that player 1 of their wood for 2 / 3 food from
    // the common stock. The owner's accept/decline decision opens here, after
    // the actor's own chain completed, mirroring the C152 scan above.
    if matches!(interrupt_result, Transition::Completed) {
        if let Some(decision) = dispatch_a159_joiner_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            let mut decision = decision;
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_A159 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }
    if matches!(interrupt_result, Transition::Completed) {
        if let Some(decision) = dispatch_a156_buyer_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            let mut decision = decision;
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_A156 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }
    // A154 主計官 (Paymaster): another player's food accumulation space use
    // (Fishing / Traveling Players) lets the owner hand that player 1 grain
    // from their supply for 1 bonus point. The owner's accept/decline decision
    // opens after the actor's own chain completed, mirroring the A156/A159
    // cross-player scans, and only when the 1-grain cost is affordable.
    if matches!(interrupt_result, Transition::Completed) {
        if let Some(decision) = dispatch_a154_paymaster_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            let mut decision = decision;
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_A154 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }
    if matches!(interrupt_result, Transition::Completed) && space == Space::TravelingPlayers {
        if let Some(decision) = dispatch_a158_culinary_artist_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            let mut decision = decision;
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_A158 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    if matches!(interrupt_result, Transition::Completed) && space == Space::Fencing {
        if let Some(mut decision) = dispatch_c167_cattle_buyer_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                crate::pending::OPTIONAL_TAIL_C167_NEXT,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    // D149 臨時労働者: another player's Quarry use lets the owner take 1 food
    // or build 1 free stable (exclusive choice). The scan follows C167 in the
    // canonical optional-tail order, before A128.
    if matches!(interrupt_result, Transition::Completed) {
        if let Some(mut decision) = dispatch_d149_casual_worker_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_D149 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    // A128 岸辺の建築士 (Riparian Builder): another player's Reed Bank use lets
    // the owner build one room at the discounted cost (optionally). The offer
    // opens after the actor's own chain completed, at the tail end so every
    // previously wired scan keeps its index, and only when the build is
    // actually performable (legal cell + full discounted cost in supply).
    if matches!(interrupt_result, Transition::Completed) && space == Space::ReedBank {
        if let Some(decision) = dispatch_a128_riparian_builder_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            let mut decision = decision;
            stamp_optional_tail(
                &mut decision,
                players[player].played_cards.len(),
                TAIL_A128 + 1,
                &tail_eligible,
            );
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    Ok(interrupt_result)
}

/// A128 岸辺の建築士 (Riparian Builder): whenever another player uses the
/// Reed Bank accumulation space, the owner may build one room, paying 1 less
/// clay for a clay room or 2 less stone for a stone room (wood rooms keep the
/// full price). The printed 「建設できる」 is optional, so the offer opens only
/// when the build is performable right now — another seat acted, at least one
/// legal room cell exists, and the discounted cost is in the owner's supply —
/// and it carries every legal cell plus the discounted cost so the owner
/// chooses the placement (or declines) instead of the engine auto-selecting.
/// Owners are scanned clockwise from the acting seat, mirroring A159.
fn dispatch_a128_riparian_builder_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    if space != Space::ReedBank {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_riparian_builder = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::A128ShoreArchitect
                )
            });
            if !is_riparian_builder {
                continue;
            }
            // The printed "may" is only performable with a legal cell and the
            // full discounted cost; without either, no decision is opened and
            // no trigger budget is spent.
            if !crate::other_player_interrupt_t3_ops::a128_can_build_discounted_room(
                &players[owner],
                actor,
                owner,
                space,
            ) {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let owner_player = &players[owner];
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "a128_riparian_builder",
                        "actor": actor,
                        "space": space,
                        "valid_cells": crate::other_player_interrupt_t3_ops::a128_valid_room_cells(owner_player),
                        "house": owner_player.house,
                        "cost": crate::other_player_interrupt_t3_ops::a128_room_cost(owner_player),
                    }),
                },
                String::new(),
                serde_json::json!({
                    "card": card_id,
                    // The actor's own After/Interrupt phases already ran, so
                    // the resume position sits past every actor card (the E148
                    // sentinel: card_index = the actor's played-card count).
                    "card_index": players[actor].played_cards.len(),
                    "effect_index": 0,
                    "phase": "Interrupt",
                }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// A154 主計官 (Paymaster): when another player uses a food accumulation space
/// (Fishing / Traveling Players), the owner may give that player 1 grain from
/// their supply to earn 1 bonus point. Declining or lacking grain opens no
/// decision. This scan is dedicated to A154's printed condition and does not
/// generalize A132's before-sow grant or other interrupt kinds.
fn dispatch_a154_paymaster_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    if !matches!(space, Space::Fishing | Space::TravelingPlayers) {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_paymaster = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::A154Quartermaster
                )
            });
            if !is_paymaster || players[owner].supply.get(Good::Grain) < 1 {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "a154_paymaster",
                        "actor": actor,
                        "space": space,
                    }),
                },
                String::new(),
                serde_json::json!({
                    "card": card_id,
                    "card_index": players[actor].played_cards.len(),
                    "effect_index": 0,
                    "phase": "Interrupt",
                }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// A158 台所の芸術家 (Culinary Artist): whenever another player uses the
/// Traveling Players (小劇場) accumulation space, the owner may exchange
/// 1 wheat, sheep, or vegetable for 4, 5, or 7 food (ledger card_text; BGA
/// wiki `?p=3267`). The printed 〜できる is optional, so no decision opens
/// unless at least one printed option is affordable for the owner.
#[allow(clippy::too_many_arguments)]
fn dispatch_a158_culinary_artist_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &[Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    if space != Space::TravelingPlayers {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_culinary_artist = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::A158KitchenArtist
                )
            });
            let options =
                crate::other_player_interrupt_t3_ops::a158_affordable_choices(&players[owner]);
            if !is_culinary_artist || options.is_empty() {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "a158_culinary_artist",
                        "actor": actor,
                        "space": space,
                        "options": options,
                    }),
                },
                String::new(),
                serde_json::json!({
                    "card": card_id,
                    "card_index": players[actor].played_cards.len(),
                    "effect_index": 0,
                    "phase": "Interrupt",
                }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// A156 買い付け人 (Buyer): when another player uses Reed Bank, a Quarry,
/// Sheep Market, or Pig Market, the owner may give that player 1 food to gain
/// one of the same item from the common stock. Declining or lacking food opens
/// no decision.
fn dispatch_a156_buyer_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    use crate::other_player_interrupt_t3_ops::A156GainedItem;
    if A156GainedItem::from_space(space).is_none() {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_buyer = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::A156Buyer
                )
            });
            if !is_buyer || players[owner].supply.get(Good::Food) < 1 {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "a156_buyer",
                        "actor": actor,
                        "space": space,
                    }),
                },
                String::new(),
                serde_json::json!({
                    "card": card_id,
                    "card_index": players[actor].played_cards.len(),
                    "effect_index": 0,
                    "phase": "Interrupt",
                }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// A159 海の指物師 (Joiner of the Sea): whenever another player uses the
/// Fishing (漁) or Reed Bank (葦原) accumulation space, the card owner MAY hand
/// that player 1 wood and take 2 (Fishing) or 3 (Reed Bank) food from the
/// common stock (ledger `card_text`). Opens the owner's accept/decline decision
/// after the actor's own chain completed, the same position as the E148
/// reserved-stable and C152 Puppeteer scans.
///
/// Owners are scanned clockwise from the acting seat so the resolution order is
/// deterministic, and the printed "may" only opens a decision when the owner
/// actually holds the 1 wood it hands over: without wood the effect is not
/// performable and no decision is forced. The deck holds a single A159, but the
/// scan still returns the first eligible owner (the same convention the other
/// cross-player scans use).
fn dispatch_a159_joiner_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    let accumulation = crate::multiplayer_and_pass_ops::MarineAccumSpace::from_space(space);
    if accumulation.a159_food_reward().is_none() {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_joiner = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::A159JoinerOfTheSea
                )
            });
            if !is_joiner {
                continue;
            }
            // The printed "may" needs 1 wood in the owner's supply: without it
            // the effect is not performable, so no decision is opened and no
            // trigger budget is spent (`marine_carpenter_can_trigger` also
            // re-checks the printed space scope and the distinct seats).
            let can_trigger = crate::multiplayer_and_pass_ops::marine_carpenter_can_trigger(
                owner,
                actor,
                accumulation,
                &players[owner].supply,
            );
            if !can_trigger {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "a159_joiner_of_the_sea",
                        "actor": actor,
                        "space": space,
                    }),
                },
                String::new(),
                serde_json::json!({
                    "card": card_id,
                    // The actor's own After/Interrupt phases already ran, so
                    // the resume position sits past every actor card (the E148
                    // sentinel: card_index = the actor's played-card count).
                    "card_index": players[actor].played_cards.len(),
                    "effect_index": 0,
                    "phase": "Interrupt",
                }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// One scan of the canonical after-worker optional-tail order at `idx`,
/// evaluated against the CURRENT state. Returns the opened offer, if any.
#[allow(clippy::too_many_arguments)]
fn scan_optional_tail_at(
    idx: u8,
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    cards: &mut crate::cards::CardState,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    previous_accumulations: Option<&BTreeMap<Space, u32>>,
    miller_resumed: bool,
) -> Result<Option<PendingDecision>, String> {
    Ok(match idx {
        TAIL_E148 => dispatch_e148_reserved_stable_trigger(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?,
        TAIL_CORD_MAKER => cord_maker_offer(card_set, players, space, previous_accumulations),
        TAIL_C152 => dispatch_c152_puppeteer_interrupt(
            card_set,
            actor,
            space,
            cards,
            players,
            event_budget,
            card_uses,
            card_use_limits,
            round,
            used_spaces,
        )?,
        TAIL_A150 => dispatch_a150_stagehand_offer(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
            round,
        )?,
        TAIL_E095 => {
            if miller_resumed {
                None
            } else {
                crate::card_events::e095_miller_offer(
                    card_set,
                    actor,
                    space,
                    players,
                    event_budget,
                    card_uses,
                    card_use_limits,
                )?
            }
        }
        TAIL_A159 => dispatch_a159_joiner_offer(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?,
        TAIL_A156 => dispatch_a156_buyer_offer(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?,
        TAIL_A154 => dispatch_a154_paymaster_offer(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?,
        TAIL_A158 => dispatch_a158_culinary_artist_offer(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?,
        crate::pending::OPTIONAL_TAIL_C167 => dispatch_c167_cattle_buyer_offer(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?,
        TAIL_D149 => dispatch_d149_casual_worker_offer(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?,
        TAIL_A128 => dispatch_a128_riparian_builder_offer(
            card_set,
            actor,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?,
        _ => None,
    })
}

/// Resume-side continuation of the after-worker optional tail. Called from
/// `resume_post_work` after the actor's remaining After/Interrupt phases
/// complete. Starting at `cursor` (the first scan not yet opened for this
/// placement), each scan is re-evaluated against the CURRENT state — an
/// earlier interrupt's settlement may have changed supplies or hands — and
/// the first offer that opens is returned stamped with the following
/// cursor, so resolving it (accept or decline) resumes at the next scan
/// instead of silently dropping every later owner. When no scan opens, the
/// returned cursor is `OPTIONAL_TAIL_DONE` and the caller proceeds to the
/// FinishPlacement tail. At most one offer opens per call, and the scan
/// order is finite, so chained resumes always terminate.
///
/// Eligibility is frozen at the trigger: `eligible` is the snapshot of
/// `(seat, card_id)` played pairs captured when this placement first
/// reached the tail (or captured here, before the first scan, for saves
/// paused before the snapshot existed). Each scan runs with ineligible
/// cards temporarily removed from the played areas, so a card played
/// during this placement (e.g. by an accepted C152) cannot retroactively
/// trigger on it, while its other current-state legality (resources,
/// hands, targets) is still re-evaluated. The played areas are restored
/// after every scan; mutations the scan itself makes (card-use charges,
/// the E148 reservation removal) persist.
///
/// This does NOT re-run the placement, the any-player pre-scan, the
/// cross-player passive tail, or the actor's phases: those already ran (or
/// re-ran from their cursors) in the steps loop of `resume_post_work`, and
/// the space/worker bookkeeping is guarded by `PostWorkResume::
/// space_applied`. Payments happen only in the per-card `apply_*`
/// resolution, exactly once per opened offer.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_optional_tail_from(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    cards: &mut crate::cards::CardState,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    previous_accumulations: Option<&BTreeMap<Space, u32>>,
    cursor: u8,
    eligible: Option<crate::pending::OptionalTailEligibility>,
    miller_resumed: bool,
) -> Result<Option<(PendingDecision, u8, crate::pending::OptionalTailEligibility)>, String> {
    let eligible = eligible.unwrap_or_else(|| capture_optional_tail_eligibility(players));
    let saved_played_cards: Vec<Vec<String>> = players
        .iter()
        .map(|player| player.played_cards.clone())
        .collect();
    for idx in cursor..crate::pending::OPTIONAL_TAIL_DONE {
        for (seat, player) in players.iter_mut().enumerate() {
            player
                .played_cards
                .retain(|id| eligible.contains(&(seat, id.clone())));
        }
        let scan = scan_optional_tail_at(
            idx,
            card_set,
            actor,
            space,
            players,
            cards,
            event_budget,
            card_uses,
            card_use_limits,
            round,
            used_spaces,
            previous_accumulations,
            miller_resumed,
        );
        for (player, saved) in players.iter_mut().zip(saved_played_cards.iter()) {
            player.played_cards.clone_from(saved);
        }
        if let Some(mut decision) = scan? {
            stamp_optional_tail(
                &mut decision,
                players[actor].played_cards.len(),
                idx + 1,
                &eligible,
            );
            return Ok(Some((decision, idx + 1, eligible)));
        }
    }
    Ok(None)
}
