//! Card-play (`CardPlayed`) event dispatchers.
//! Extracted mechanically from `src/card_events/dispatch.rs` (Issue #3409) with no behavior changes.

use super::*;

// --- Public Dispatcher Entry Points ---
// Dispatch all phases for a card play action.
//
// Returns `Ok(Transition::Completed)` when the play's Replace/Before phases
// fully resolved. A play-time interrupt (a choice in a card's Before phase)
// canNOT be represented here — the cost/zone move prerequisites are already
// mid-flight on the caller's working clone — so it is aborted with a precise
// `Err` rather than silently dropping a `Transition::Paused` (Issue #268
// R2-P0-2). Test-only probes pause via `dispatch_after_worker` instead; the
// resume contract covers the post-work chain.
// Only the newly played card's Replace/Before effects are resolved (prerequisites gate the play,
// on-play gains/passives apply once). Already-played cards' effects are NOT re-fired.
//
// `is_improvement_action` indicates whether this play originates from a "Major or Minor
// Improvement" action (2016 Lookout p.8: "Each time you take a 'Major or Minor Improvement'
// action to play an improvement from your hand, you also get 3 food."; Issue #390 decision in
// docs/rule-decisions.md). Only when true does the Phase 4b scan fire
// `AfterImprovementPlayedGain` (A109 小商人). This excludes MeetingPlace,
// FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor, Lessons/ExtraLessons +
// PlayOccupation, and card-granted Minor-only actions. B049 天秤
// (`AfterPlacementGainIfImprovementsEqualOccupations`) runs for every minor-improvement play
// regardless of `is_improvement_action`.
//
// `used_spaces` is the ACTOR's own round-scoped placement history
// (`PublicState::used_by_player[actor]`, `model::owned_used_spaces`), NOT the
// global `PublicState::used`: B004 薪の山 resolves it as the number of the
// owner's own persons standing on accumulation spaces (printed card text;
// `person_on_accumulation_space` in `docs/bga-card-effect-vocabulary.md`), and
// the CardPlayed path has no other reader of the set.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_play<'a>(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: impl Into<super::super::CardPlaySpaces<'a>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_play_with_accumulations(
        card_set,
        player,
        new_card_id,
        extra_food_paid,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        is_improvement_action,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_accumulations<'a>(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: impl Into<super::super::CardPlaySpaces<'a>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    // No public board accumulations or card stacks on this legacy path:
    // the C072 immediate field phase reads empty accumulations and skips
    // the D126 stack take (production callers use the `_and_space` entry).
    let accumulations = BTreeMap::new();
    let mut card_stacks = crate::card_stack::CardStackRegistry::new();
    dispatch_play_with_accumulations_and_space(
        card_set,
        player,
        new_card_id,
        extra_food_paid,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        is_improvement_action,
        None,
        &accumulations,
        &mut card_stacks,
        &mut BTreeMap::new(),
    )
}

/// Same play dispatch as `dispatch_play`, additionally threading the public
/// card accumulations and the space the play resolved on. `used_spaces` keeps
/// the same meaning: the actor's own round-scoped placements (B004's
/// per-person accumulation count).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_accumulations_and_space<'a>(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: impl Into<super::super::CardPlaySpaces<'a>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
    played_on_space: Option<Space>,
    // Public board accumulations (read-only) and card stacks (mutable),
    // threaded for C072's immediate field phase: harvest-field rules such
    // as A104 count the wood piles, and the D126 stack take draws from the
    // registry. Production callers pass the real public state; the legacy
    // `dispatch_play_with_accumulations` wrapper passes empty ones.
    accumulations: &BTreeMap<Space, u32>,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    card_uses_game: &mut BTreeMap<String, u32>,
) -> Result<(), String> {
    dispatch_play_with_board_spaces(
        card_set,
        player,
        new_card_id,
        extra_food_paid,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        is_improvement_action,
        played_on_space,
        accumulations,
        card_stacks,
        card_uses_game,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_board_spaces<'a>(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: impl Into<super::super::CardPlaySpaces<'a>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
    played_on_space: Option<Space>,
    // Public board accumulations (read-only) and card stacks (mutable),
    // threaded for C072's immediate field phase: harvest-field rules such
    // as A104 count the wood piles, and the D126 stack take draws from the
    // registry. Production callers pass the real public state; the legacy
    // `dispatch_play_with_accumulations` wrapper passes empty ones.
    accumulations: &BTreeMap<Space, u32>,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    // Per-game card use counts, threaded so on-play grain receipts (B021) and
    // use-limited effects land in the real game-lifetime ledger.
    card_uses_game: &mut BTreeMap<String, u32>,
    animal_accumulations_mut: Option<&mut BTreeMap<Space, u32>>,
    space_extra_goods: Option<&mut BTreeMap<Space, BTreeMap<Good, u32>>>,
) -> Result<(), String> {
    let player_count = players.len();
    // C100's final-scoring rule needs the round in which it was played.
    // Record it at the common dispatcher entry so every engine play route
    // (Lessons, granted plays, and other card-play actions) uses the same
    // ledger as the boardless play projection.
    if let Some(card) = card_set.definition(new_card_id) {
        crate::bonus_scoring_ops::record_play_round_for_scoring(
            card,
            &mut players[player],
            new_card_id,
            round,
        );
    }
    let placements = used_spaces.into();
    let used_spaces = placements.spaces.as_ref();
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let improvement_count_before = players[player].improvements.len();
    // B109 Paper Maker: whenever an occupation is played while B109 is already
    // in play, offer paying 1 wood to gain 1 food per occupation already in play.
    if pending.is_none()
        && card_set
            .definition(new_card_id)
            .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
    {
        let occ_before = players[player]
            .played_cards
            .iter()
            .filter(|id| {
                id.as_str() != new_card_id
                    && card_set
                        .definition(id)
                        .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
            })
            .count();
        if occ_before > 0 {
            'b109_scan: for id in &players[player].played_cards {
                if id.as_str() == new_card_id {
                    continue;
                }
                if let Some(def) = card_set.definition(id) {
                    for effect in &def.effects {
                        if let CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                            give,
                            give_amount,
                            food_per_occupation,
                        } = effect
                        {
                            if players[player].supply.get(*give) >= *give_amount {
                                *pending = Some(PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::Custom {
                                        source_card: id.clone(),
                                        payload: serde_json::json!({
                                            "type": "after_worker_optional",
                                            "card": "B109",
                                            "action": "optional_food_per_occupation",
                                            "cost_good": give,
                                            "cost_amount": give_amount,
                                            "food_gain": (occ_before as u32)
                                                .saturating_mul(*food_per_occupation),
                                        }),
                                    },
                                    String::new(),
                                    serde_json::json!({}),
                                ));
                                break 'b109_scan;
                            }
                        }
                    }
                }
            }
        }
    }
    // E167 酪農家 (Dairy Crier): on play, every player (including the
    // owner) independently chooses one gain option
    // (`decision_owner: affected_player`). The play executor cannot pause
    // its Before phase (Issue #268 R2-P0-2), so — like B109/C072 above —
    // this dedicated scan stamps the first affected player's decision
    // into `pending` directly; each resolution queues the next affected
    // player (see the `e167_dairy_crier` arm in
    // `model::pending_resume`), and the owner's extra animal is granted
    // when the queue empties. The order is the B6 targeting rule
    // `AffectedPlayersTurnOrder` (turn order starting from the acting
    // player/owner, `player_targeting::turn_order_from`) — its ordering
    // rule is reused unchanged (Issue #2321).
    if pending.is_none() {
        if let Some(new_card) = card_set.definition(new_card_id) {
            for (effect_index, effect) in new_card.effects.iter().enumerate() {
                let CardEffect::OnPlayEachPlayerChooseGain {
                    good_options,
                    animal_option,
                    owner_extra_animal,
                    owner_extra_amount,
                } = effect
                else {
                    continue;
                };
                let order = crate::player_targeting::turn_order_from(players.len(), player);
                if let Some((&first, rest)) = order.split_first() {
                    let card_index = players[player]
                        .played_cards
                        .iter()
                        .rposition(|id| id.as_str() == new_card_id)
                        .unwrap_or(0);
                    // `Good` has no animal variants, so the sheep/food pick
                    // cannot ride `PendingKind::ChooseGain`: the offers
                    // travel as a typed `Custom` payload (the A003/C142
                    // precedent) and the resolver validates the choice
                    // against them before granting anything.
                    let good_offers = good_options
                        .iter()
                        .map(
                            |&(good, amount)| serde_json::json!({ "good": good, "amount": amount }),
                        )
                        .collect::<Vec<_>>();
                    let animal_offer = animal_option.map(|(animal, amount)| {
                        serde_json::json!({ "animal": animal, "amount": amount })
                    });
                    *pending = Some(PendingDecision::new(
                        0,
                        first,
                        crate::pending::PendingKind::Custom {
                            source_card: new_card_id.to_owned(),
                            payload: serde_json::json!({
                                "good_options": good_offers,
                                "animal_option": animal_offer,
                            }),
                        },
                        String::new(),
                        serde_json::json!({
                            "type": "e167_dairy_crier",
                            "card": new_card_id,
                            "owner": player,
                            "remaining_players": rest,
                            "owner_extra_animal": owner_extra_animal,
                            "owner_extra_amount": owner_extra_amount,
                            "card_index": card_index,
                            "effect_index": effect_index,
                            "phase": "Interrupt",
                        }),
                    ));
                }
                break;
            }
        }
    }
    // E105 開拓者 (Pioneer): when played, the owner chooses 1 building
    // resource from `options` (wood / clay / reed / stone, amount 1) and
    // additionally gains `bonus_amount` of `bonus_good` (1 food) from the
    // general supply. Grant the fixed bonus up-front and stamp the
    // mandatory `PendingKind::ChooseGain` decision (or queue it behind an
    // already-pending play decision such as B109 so neither is lost).
    if let Some(new_card) = card_set.definition(new_card_id) {
        for (effect_index, effect) in new_card.effects.iter().enumerate() {
            let CardEffect::OnPlayChoiceAndBonusGain {
                options,
                bonus_good,
                bonus_amount,
            } = effect
            else {
                continue;
            };
            let gain_options: Vec<crate::pending::GainOption> = options
                .iter()
                .filter(|opt| opt.per_animal.is_none())
                .map(|opt| crate::pending::GainOption {
                    good: opt.good,
                    amount: opt.amount,
                })
                .collect();
            if gain_options.is_empty() {
                continue;
            }
            let total = players[player]
                .supply
                .get(*bonus_good)
                .checked_add(*bonus_amount)
                .ok_or("resource overflow")?;
            players[player].supply.set(*bonus_good, total);
            let card_index = players[player]
                .played_cards
                .iter()
                .rposition(|id| id.as_str() == new_card_id)
                .unwrap_or(0);
            if let Some(existing) = pending.as_mut() {
                // PR #3688 P1: append a typed queue entry carrying the
                // choosing owner and the firing receipt (played-card index
                // + effect index). The PostWork resume hands the queue to
                // a nested child or opens it for `owner` — never for the
                // work action's player by default, and never overwriting
                // an earlier queued choice.
                crate::pending::push_queued_on_play_choice(
                    &mut existing.context,
                    crate::pending::QueuedOnPlayChoice {
                        owner: player,
                        source_card: new_card_id.to_owned(),
                        options: gain_options,
                        card_index,
                        effect_index,
                    },
                )?;
            } else {
                *pending = Some(PendingDecision::new(
                    0,
                    player,
                    crate::pending::PendingKind::ChooseGain {
                        source_card: new_card_id.to_owned(),
                        options: gain_options,
                    },
                    String::new(),
                    serde_json::json!({
                        "card": new_card_id,
                        "phase": "OnPlay",
                        "card_index": card_index,
                        "effect_index": effect_index,
                    }),
                ));
            }
        }
    }
    // C146 工房の助手 (Workshop Assistant): on play, place one distinct
    // pair of two different building resources from the general supply
    // onto this card for each improvement in front of the owner (minor
    // improvements in play included, at most the six possible pairs).
    // Like E167 above, the play executor cannot pause its Before phase
    // (Issue #268 R2-P0-2), so this dedicated scan stamps the owner's
    // placement decision into `pending` directly; the resolver
    // (`model::pending_resume`) validates the chosen pairs against the
    // offers and records them in `PublicState::card_storage`. The card
    // is played once per game, so the stored pairs are still empty here
    // and every candidate pair is offerable; the resolver re-checks
    // against the live storage regardless.
    if pending.is_none() {
        if let Some(new_card) = card_set.definition(new_card_id) {
            for (effect_index, effect) in new_card.effects.iter().enumerate() {
                if !matches!(effect, CardEffect::OnPlayPlaceResourcePairsOnImprovements) {
                    continue;
                }
                let count = crate::cards::improvement_count_in_front(card_set, &players[player])
                    .min(6) as usize;
                if count > 0 {
                    let card_index = players[player]
                        .played_cards
                        .iter()
                        .rposition(|id| id.as_str() == new_card_id)
                        .unwrap_or(0);
                    *pending = Some(PendingDecision::new(
                        0,
                        player,
                        crate::pending::PendingKind::PlaceResourcePairsOnCard {
                            source_card: new_card_id.to_owned(),
                            candidate_pairs: crate::cards::C146_RESOURCE_PAIRS.to_vec(),
                            count,
                        },
                        String::new(),
                        serde_json::json!({
                            "card": new_card_id,
                            "card_index": card_index,
                            "effect_index": effect_index,
                            "phase": "Interrupt",
                        }),
                    ));
                }
                break;
            }
        }
    }
    // B163 Pastor: on play, if the owner is the ONLY player with exactly
    // `rooms` rooms, immediately grant all listed goods.
    if let Some(new_card) = card_set.definition(new_card_id) {
        for effect in &new_card.effects {
            if let CardEffect::OnPlayGainIfOnlyOwnerWithRooms { rooms, gains } = effect {
                let target = usize::from(*rooms);
                let owner_rooms = players[player]
                    .farm
                    .iter()
                    .filter(|c| c.tile == crate::model::Tile::Room)
                    .count();
                let only_owner = owner_rooms == target
                    && players.iter().enumerate().all(|(i, other)| {
                        i == player
                            || other
                                .farm
                                .iter()
                                .filter(|c| c.tile == crate::model::Tile::Room)
                                .count()
                                != target
                    });
                if only_owner {
                    for (good, amount) in gains {
                        let next = players[player]
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        players[player].supply.set(*good, next);
                    }
                }
            }
        }
    }
    // C072 収穫祭計画 (Harvest Festival Planning): on play, immediately run
    // the owner's field phase, then grant a "Major or Minor Improvement"
    // action. The play executor cannot pause its Before phase (Issue #268
    // R2-P0-2), so — like B109 above — this dedicated scan runs the field
    // phase and stamps the decision into `pending` directly; the engine's
    // post-work pause chain (`ChainStep::AfterWorker`) then owns the
    // resume, exactly as for A095's grant. The generic Before scan stays
    // dormant for this variant (see `effect_condition_holds`).
    if pending.is_none()
        && card_set.definition(new_card_id).is_some_and(|card| {
            card.effects
                .contains(&CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement)
        })
    {
        // Field-phase card effects first (they count the standing fields),
        // into a throwaway pending slot: harvest-field effects never pause
        // here, mirroring `harvest_fields` discarding that dispatch's
        // Transition.
        let mut field_pending = None;
        dispatch_harvest_field_with_accumulations(
            card_set,
            player,
            cards,
            players,
            card_accumulations,
            improvement_market,
            delayed_well,
            round,
            used_spaces,
            accumulations,
            event_budget,
            card_uses,
            card_use_limits,
            &mut field_pending,
        )?;
        // Then the crops themselves (plus field stones, card fields and
        // the D126/E072 inline hooks).
        let (grain, stack_grain) = crate::harvest::yield_field_phase_for_player(
            &mut players[player],
            player,
            card_set,
            Some(card_stacks),
        )?;
        settle_grain_receipt(
            &mut players[player],
            card_accumulations,
            card_uses_game,
            round,
            grain,
            crate::trigger_phase::GainSource::HarvestField,
        )?;
        for _ in 0..stack_grain {
            settle_grain_receipt(
                &mut players[player],
                card_accumulations,
                card_uses_game,
                round,
                1,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
        // Candidates are computed AFTER the field phase, so a major or
        // minor the yielded crops can pay for is offered. The printed
        // action is mandatory: with candidates the owner cannot decline,
        // and with none the effect resolves without pausing (A023/A095
        // precedent).
        let options = super::super::worker::major_or_minor_improvement_options(
            card_set,
            &players[player],
            &cards.hands[player],
            improvement_market,
            round,
        );
        if !options.is_empty() {
            // The granting space is informational on this decision kind:
            // the play's own space when the caller knows it, else the
            // canonical Major-or-Minor action space.
            let trigger_space = played_on_space.unwrap_or(Space::MajorImprovement);
            *pending = Some(PendingDecision::new(
                0,
                player,
                crate::pending::PendingKind::MajorOrMinorImprovementAction {
                    source_card: new_card_id.to_string(),
                    options,
                    trigger_space,
                    declinable: false,
                },
                String::new(),
                serde_json::json!({ "card": new_card_id, "space": trigger_space }),
            ));
        }
    }
    // E025 Bumper Crop: on play, immediately run the owner-only field phase
    // (no feeding/breeding, no granted improvement action; C072 sibling
    // above runs the same field phase plus the grant). Dedicated scan like
    // C072: the generic Before scan stays dormant for this variant.
    if pending.is_none()
        && card_set.definition(new_card_id).is_some_and(|card| {
            card.effects
                .contains(&CardEffect::OnPlayRunFieldPhaseOnlyOwner)
        })
    {
        let mut field_pending = None;
        dispatch_harvest_field_with_accumulations(
            card_set,
            player,
            cards,
            players,
            card_accumulations,
            improvement_market,
            delayed_well,
            round,
            used_spaces,
            accumulations,
            event_budget,
            card_uses,
            card_use_limits,
            &mut field_pending,
        )?;
        let (grain, stack_grain) = crate::harvest::yield_field_phase_for_player(
            &mut players[player],
            player,
            card_set,
            Some(card_stacks),
        )?;
        settle_grain_receipt(
            &mut players[player],
            card_accumulations,
            card_uses_game,
            round,
            grain,
            crate::trigger_phase::GainSource::HarvestField,
        )?;
        for _ in 0..stack_grain {
            settle_grain_receipt(
                &mut players[player],
                card_accumulations,
                card_uses_game,
                round,
                1,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
    }
    // E095 restricts the normal purchase action to baking majors.
    use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;
    if pending.is_none()
        && card_set.definition(new_card_id).is_some_and(|card| {
            card.effects
                .contains(&CardEffect::OtherPlayerInterruptCard {
                    kind: OtherPlayerInterruptCardKind::E095Miller,
                })
        })
    {
        use crate::model::Improvement::{
            ClayOven, Fireplace2, Fireplace3, Hearth4, Hearth5, StoneOven,
        };
        let payer = &players[player];
        let options: Vec<_> = improvement_market
            .iter()
            .copied()
            .filter(|&imp| {
                matches!(
                    imp,
                    Fireplace2 | Fireplace3 | Hearth4 | Hearth5 | ClayOven | StoneOven
                )
            })
            .filter_map(|imp| {
                crate::engine::payable_major_cost_with_cards(
                    &card_set.definitions,
                    payer,
                    imp,
                    false,
                )
                .transpose()
                .map(|cost| {
                    cost.map(|cost| crate::pending::MajorOrMinorOption::Major {
                        improvement_id: imp.id().to_string(),
                        cost,
                    })
                })
            })
            .collect::<Result<_, _>>()?;
        if !options.is_empty() {
            consume_budget(event_budget)?;
            let limit = card_use_limits
                .get(new_card_id)
                .copied()
                .unwrap_or(u32::MAX);
            check_card_use(card_uses, new_card_id, EventKind::CardPlayed, limit)?;
            let trigger_space = played_on_space.unwrap_or(Space::Lessons);
            *pending = Some(PendingDecision::new(
                0,
                player,
                crate::pending::PendingKind::MajorOrMinorImprovementAction {
                    source_card: new_card_id.to_string(),
                    options,
                    trigger_space,
                    declinable: true,
                },
                String::new(),
                serde_json::json!({ "card": new_card_id, "space": trigger_space }),
            ));
        }
    }
    // For on-play effects the actor also supplies the start-player placeholder;
    // game-lifetime receipt guards are always stored in the real ledger.
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        animal_accumulations_mut,
        space_extra_goods,
        player_count,
    };

    let trigger = PhaseTriggerData {
        space: played_on_space,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        site: EventKind::CardPlayed,
        event_kind: EventKind::CardPlayed,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
    };

    // Phase 1: Replace (prerequisites) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Replace,
        &trigger,
        new_card_id,
        &all_players,
        placements.accumulation_people,
    )? {
        // A prerequisite cannot require a choice; treat as an engine error.
        return Err("play prerequisites must resolve immediately".into());
    }

    // D060 must still own the Pottery during the Replace check above.
    // Return it once, before resolving gains or notifying other players.
    if new_card_id == "D060" {
        let owned = &mut ctx.player.improvements;
        let index = owned
            .iter()
            .position(|&major| major == crate::model::Improvement::Pottery)
            .ok_or("D060 requires Pottery")?;
        ctx.improvement_market.push(owned.remove(index));
    }

    // D059 掘り土窯 (Earth Oven) returns the Fireplace it upgraded from to the
    // supply board, after the Replace prerequisite (HasImprovementAnyOf over
    // the two Fireplaces) has seen it. The printed cost_expr option list is
    // fireplace_2 / fireplace_3 only, never a Cooking Hearth.
    if new_card_id == "D059" {
        let owned = &mut ctx.player.improvements;
        let index = owned
            .iter()
            .position(|major| {
                matches!(
                    major,
                    crate::model::Improvement::Fireplace2 | crate::model::Improvement::Fireplace3
                )
            })
            .ok_or("D059 requires a Fireplace to return")?;
        ctx.improvement_market.push(owned.remove(index));
    }

    // A060 東洋かまど (Oriental Fireplace) returns one Fireplace or Cooking
    // Hearth to its designated major-improvement supply board space after the
    // Replace prerequisite has seen it. The spec `play.cost_expr` lists all
    // four hearths; the first matching improvement in the owner's list is
    // returned when several are owned (player selection is still a known gap).
    if new_card_id == "A060" {
        let owned = &mut ctx.player.improvements;
        let index = owned
            .iter()
            .position(|major| {
                matches!(
                    major,
                    crate::model::Improvement::Fireplace2
                        | crate::model::Improvement::Fireplace3
                        | crate::model::Improvement::Hearth4
                        | crate::model::Improvement::Hearth5
                )
            })
            .ok_or("A060 requires a Fireplace or Cooking Hearth to return")?;
        ctx.improvement_market.push(owned.remove(index));
    }

    // C060 陶工の小窯 (Small Potter's Oven) returns the Clay Oven or Stone
    // Oven it upgraded from to the major-improvement supply board, after the
    // HasImprovementAnyOf prerequisite has seen it.
    if new_card_id == "C060" {
        let owned = &mut ctx.player.improvements;
        let index = owned
            .iter()
            .position(|major| {
                matches!(
                    major,
                    crate::model::Improvement::ClayOven | crate::model::Improvement::StoneOven
                )
            })
            .ok_or("C060 requires an Oven to return")?;
        ctx.improvement_market.push(owned.remove(index));
    }

    // Phase 2: Before (on-play gains, passives) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        new_card_id,
        &all_players,
        placements.accumulation_people,
    )? {
        // A choice in a play's Before phase is a play-time interrupt. The play
        // transaction (cost payment + hand->played zone move) is already applied
        // on the caller's working clone and cannot be resumed here, so abort the
        // play with a precise `Err`. Returning it (instead of an Ok(Paused) the
        // callers dropped) is what stops the interrupt being silently discarded
        // (Issue #268 R2-P0-2). The `Err` propagates out of `execute_work`
        // before the working clone is committed, so the pre-play state stays
        // intact.
        return Err(
            "play-time interrupt during a card's Before phase is not supported by the \
             work executor"
                .into(),
        );
    }

    // A096: the Before phase credited the wood. During Lessons there is
    // no round-opening queue runner, so expose the same action immediately.
    if new_card_id == "A096" {
        if let Some(entry) = super::super::round::queue_task_artisan_minor(&mut ctx) {
            *ctx.pending = Some(PendingDecision::new(
                0,
                player,
                crate::pending::PendingKind::RoundSpace {
                    round,
                    entries: vec![entry],
                },
                String::new(),
                serde_json::json!({ "card": new_card_id }),
            ));
        }
    }

    // E106 急ぎの売り手 (Emergency Seller): the printed 「このカードを出したとき、
    // すぐに家族1人につき建築資材1つを食料に替えられる」 optional exchange.
    // The owner picks the material split, so the play pauses on a Custom
    // decision naming the shared family-size cap and the sellable stock; the
    // resolution (`model::pending_resume::apply_e106_emergency_seller`) pays
    // wood/clay at 2 food each and reed/stone at 3 food each through
    // `on_play_immediate_ops::apply_emergency_seller_exchange`. With no
    // building resource in stock there is nothing to offer. The one-shot
    // headless path declines through `PendingDecision::default_resolution`.
    if new_card_id == "E106" && ctx.pending.is_none() {
        let cap = ctx.player.family;
        let available: Vec<serde_json::Value> = [
            crate::model::Good::Wood,
            crate::model::Good::Clay,
            crate::model::Good::Reed,
            crate::model::Good::Stone,
        ]
        .into_iter()
        .filter(|good| ctx.player.supply.get(*good) > 0)
        .map(|good| {
            serde_json::json!({
                "good": good,
                "count": ctx.player.supply.get(good),
                "food_each": crate::on_play_immediate_ops::emergency_seller_food_rate(good)
                    .unwrap_or(0),
            })
        })
        .collect();
        if cap >= 1 && !available.is_empty() {
            *ctx.pending = Some(PendingDecision::new(
                0,
                player,
                crate::pending::PendingKind::Custom {
                    source_card: "E106".to_owned(),
                    payload: serde_json::json!({ "type": "e106_emergency_seller" }),
                },
                String::new(),
                serde_json::json!({
                    "type": "e106_emergency_seller",
                    "cap": cap,
                    "available": available,
                }),
            ));
        }
    }

    // B167 厩舎長 (Stable Sergeant): the printed 「このカードを出したとき、
    // 食料2を払えば、羊1と猪1と牛1を得る。ただし、3頭をすべて農場に飼え
    // なければ得られない」 optional exchange. Offered only when the owner
    // holds 2 food and all three animals fit at once (all-or-nothing);
    // `model::pending_resume::apply_b167_stable_master` pays and places on
    // acceptance. The one-shot headless path declines through
    // `PendingDecision::default_resolution`.
    if new_card_id == "B167"
        && ctx.pending.is_none()
        && crate::on_play_immediate_batch_ops::b167_stable_master_available(
            ctx.player,
            ctx.card_set,
        )
    {
        *ctx.pending = Some(PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "B167".to_owned(),
                payload: serde_json::json!({ "type": "b167_stable_master" }),
            },
            String::new(),
            serde_json::json!({
                "type": "b167_stable_master",
                "food_cost": 2,
                "gains": [
                    {"animal": "sheep", "amount": 1},
                    {"animal": "boar", "amount": 1},
                    {"animal": "cattle", "amount": 1},
                ],
            }),
        ));
    }

    // E097 受益者 (Beneficiary): the Before-phase scan no-ops this effect
    // (the play executor cannot pause inside Before — Issue #268 R2-P0-2).
    // Here, after the Before phase and after the caller's hand→played zone
    // move, E097 itself counts toward the occupation total: exactly 3
    // occupations in front means the printed follow-up offer opens. The two
    // halves are independent and optional — play another occupation for an
    // occupation cost of 1 food (PLUS the selected card's printed individual
    // cost, which a card effect cannot remove), and/or play a minor at its
    // normal cost. The offer only opens when at least one follow-up is legal.
    // The one-shot headless path auto-declines through
    // `PendingDecision::default_resolution` (the B028/E115 precedent); the
    // apply flow pauses the decision with the normal PostWork continuation
    // (`space_applied: false`), so the Lessons worker is committed only after
    // the follow-up plays resolve. Resolution runs the chosen plays through
    // the canonical helpers in `model::pending_resume` with snapshot rollback
    // on any nested decision or error.
    if new_card_id == "E097" {
        let occupation_count = ctx
            .player
            .played_cards
            .iter()
            .filter(|id| {
                ctx.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
            })
            .count();
        if occupation_count == 3 {
            let play_context =
                crate::cards::CardPlayContext::with_worker_spaces(ctx.round, Some(ctx.used_spaces))
                    .with_card_counters(ctx.card_accumulations.get(&ctx.card_owner));
            let player_ref: &crate::model::Player = ctx.player;
            let card_set: &crate::cards::CardSet = ctx.card_set;
            let hand = ctx.cards.hands.get(ctx.card_owner);
            // Occupation candidates: playable with the extra 1 food
            // occupation cost on top of the printed individual cost.
            let occupation_candidates: Vec<String> = hand
                .map(|hand| {
                    hand.iter()
                        .filter(|held| {
                            card_set.definition(held).is_some_and(|card| {
                                card.kind == crate::cards::CardKind::Occupation
                                    && crate::cards::can_play_in_context(
                                        card_set,
                                        card,
                                        player_ref,
                                        play_context,
                                        1,
                                    )
                            })
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            // Quote immediate minors for a decline of the occupation. Keep
            // the actual hand's other minor channels for re-quotation after
            // an accepted occupation; the second play validates live costs.
            let minor_hand_candidates: Vec<String> = hand
                .into_iter()
                .flatten()
                .filter(|held| {
                    card_set.definition(held).is_some_and(|card| {
                        matches!(
                            card.kind,
                            crate::cards::CardKind::MinorImprovement
                                | crate::cards::CardKind::MultiType
                        )
                    })
                })
                .cloned()
                .collect();
            let minor_candidates: Vec<String> = minor_hand_candidates
                .iter()
                .filter(|held| {
                    card_set.definition(held).is_some_and(|card| {
                        crate::cards::can_play_in_context(
                            card_set,
                            card,
                            player_ref,
                            play_context,
                            0,
                        )
                    })
                })
                .cloned()
                .collect();
            if !occupation_candidates.is_empty() || !minor_candidates.is_empty() {
                *ctx.pending = Some(PendingDecision::new(
                    0,
                    player,
                    crate::pending::PendingKind::Custom {
                        source_card: "E097".to_owned(),
                        payload: serde_json::json!({ "type": "e097_beneficiary_play" }),
                    },
                    String::new(),
                    serde_json::json!({
                        "type": "e097_beneficiary_play",
                        "occupation_candidates": occupation_candidates,
                        "minor_candidates": minor_candidates,
                        "minor_hand_candidates": minor_hand_candidates,
                    }),
                ));
            }
        }
    }

    // Phase 3: Core action (card is moved to played zone — handled by caller via move_card)

    // Phase 4: After — card-play dependent triggers owned by EARLIER played
    // cards. C116 調度品職人 (`AfterOccupationGainPerFoodCost`): each time the owner
    // plays an occupation after it, it grants wood per food paid as that
    // occupation's occupation cost (the Lessons/ExtraLessons fee). The 2016
    // Lookout appendix defines the occupation cost as the food paid on the
    // "Lessons" action space and the card's own printed cost as the separate
    // "individual cost", so only the fee feeds the multiplier. C068 書棚
    // (`AfterOccupationGain`): each time the owner plays an occupation after it,
    // grants a fixed amount of the specified good, independent of the occupation's
    // cost. The new card is already last in `played_cards` (the caller ran the zone
    // move), so the scan covers exactly the cards played "before this one".
    if let Some(new_card) = card_set.definition(new_card_id) {
        // D118 唐変木 (Bonehead): EVERY card play (this card included, per the
        // printed effect) makes it grant 1 wood from the card, so its scan
        // covers the whole played zone.
        {
            let played = ctx.player.played_cards.clone();
            for id in &played {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterCardPlayGainFromCard { good, amount } = effect else {
                        continue;
                    };
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    handle_after_card_play_gain_from_card(&mut ctx, player, id, good, *amount)?;
                }
            }
        }
        // E031 室内装飾品 (Upholstery): each improvement PLAYED after it (a
        // minor improvement; major improvements go through the clay-
        // construction scan) places one reed on the card.
        if new_card.kind == crate::cards::CardKind::MinorImprovement {
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1);
            for id in &played[..owned] {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterAnyImprovementPlaceOnCard {
                        good,
                        amount,
                        points_per,
                    } = effect
                    else {
                        continue;
                    };
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    handle_after_any_improvement_place_on_card(
                        &mut ctx,
                        player,
                        id,
                        good,
                        *amount,
                        *points_per,
                        &trigger,
                    )?;
                }
            }
            // A055 物置 (Junk Room): each MinorImprovement played (including
            // A055 itself when `include_self == true`) grants `amount` of `good`.
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1);
            for (idx, id) in played.iter().enumerate() {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterImprovementGain {
                        good,
                        amount,
                        include_self,
                    } = effect
                    else {
                        continue;
                    };
                    if idx >= owned && !*include_self {
                        continue;
                    }
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    let p = &mut ctx.player;
                    let next = p
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(*good, next);
                }
            }
            // D080 レンガハンマー (Brick Hammer): playing a minor improvement
            // whose PRINTED cost contains at least `cost_min_amount` of
            // `cost_good` (printed: 2 clay) grants `amount` of `good` after the
            // play. The printed cost is the card's definition cost plus, for
            // choice-cost cards, the most expensive branch
            // (`cards::printed_minor_improvement_cost`) — what the owner paid
            // never changes the judgment. The new card is already last in
            // `played_cards`, and its own printed cost decides whether D080
            // itself triggers (printed wood-or-food: never).
            let printed_minor_cost =
                crate::cards::printed_minor_improvement_cost(new_card, ctx.round);
            crate::engine::grant_after_improvement_printed_cost_gain(
                ctx.player,
                &card_set.definitions,
                &printed_minor_cost,
            )?;
        }
        if new_card.kind == crate::cards::CardKind::Occupation {
            // Food paid as the occupation cost (2016 Lookout appendix: "The
            // occupation cost is what you must pay when playing the occupation
            // card from your hand. It is stated on the 'Lessons' action space.
            // The (rather rare) individual cost is printed on the occupation
            // card itself."). C116 counts the occupation cost only, so the
            // Lessons/ExtraLessons fee is the whole multiplier; the played
            // occupation's own printed food cost is the individual cost and
            // never feeds it.
            let food_paid = extra_food_paid;
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1); // exclude the new card
            for id in &played[..owned] {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    // C116: AfterOccupationGainPerFoodCost — only triggers if food was paid
                    if let CardEffect::AfterOccupationGainPerFoodCost { good, amount } = effect {
                        if food_paid > 0 {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            let total = amount
                                .checked_mul(food_paid)
                                .ok_or("occupation-play bonus overflow")?;
                            let p = &mut ctx.player;
                            let next = p
                                .supply
                                .get(*good)
                                .checked_add(total)
                                .ok_or("resource overflow")?;
                            p.supply.set(*good, next);
                        }
                        continue;
                    }
                    // C068: AfterOccupationGain — triggers for any occupation, fixed amount
                    if let CardEffect::AfterOccupationGain { good, amount } = effect {
                        consume_budget(ctx.event_budget)?;
                        let limit = ctx
                            .card_use_limits
                            .get(id.as_str())
                            .copied()
                            .unwrap_or(u32::MAX);
                        check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                        let p = &mut ctx.player;
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                    }
                    // E163 女パトロン (Patroness): each time the owner plays an
                    // occupation AFTER this card, the owner gains one building
                    // resource (wood / clay / reed / stone) of choice. The
                    // printed effect is mandatory (`optional: false`,
                    // data/bga-card-specs/E163.json), so the scan opens the
                    // shared `PendingKind::ChooseGain` decision for the acting
                    // player — the owner — and the ordinary resolution path
                    // credits the chosen good. The scan walks the cards played
                    // BEFORE the new occupation, so E163 itself, occupations
                    // played before it and other players' occupations never
                    // fire it. The mandatory choice keeps the single pending
                    // slot ahead of the optional B025 bake offer.
                    if let CardEffect::AfterOccupationChooseGain { options } = effect {
                        if ctx.pending.is_none() {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            *ctx.pending = Some(PendingDecision::new(
                                0,
                                player,
                                crate::pending::PendingKind::ChooseGain {
                                    source_card: id.clone(),
                                    options: options
                                        .iter()
                                        .map(|&(good, amount)| crate::pending::GainOption {
                                            good,
                                            amount,
                                        })
                                        .collect(),
                                },
                                String::new(),
                                serde_json::json!({ "card": id, "occupation": new_card_id }),
                            ));
                        }
                    }
                    // B049 天秤: after this occupation's zone move, if the
                    // improvements in front and the occupations are equal
                    // (both counts include the new occupation), gain food.
                    if let CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                        good,
                        amount,
                    } = effect
                    {
                        handle_after_placement_gain_if_improvements_equal_occupations(
                            &mut ctx,
                            id,
                            trigger.event_kind,
                            *good,
                            *amount,
                        )?;
                    }
                    // D042 教育手当 (Education Bonus): non-retroactive reward based on
                    // the 1-indexed order of the occupation just played (already in
                    // `ctx.player.played_cards`).
                    if let CardEffect::AfterOccupationPlayOrderReward { rewards } = effect {
                        let occ_order = crate::cards::occupation_count(card_set, ctx.player);
                        if let Some(reward) =
                            occ_order.checked_sub(1).and_then(|idx| rewards.get(idx))
                        {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            match reward {
                                crate::cards::OccupationOrderReward::Gain { good, amount } => {
                                    gain_good(&mut ctx, *good, *amount)?;
                                }
                                crate::cards::OccupationOrderReward::PlowField { amount } => {
                                    let _placed = crate::engine::auto_plow_up_to_fields(
                                        ctx.player, *amount, true,
                                    )?;
                                }
                            }
                        }
                    }
                }
            }
            // E089 厩大工 (Stallwright): after playing the 2nd, 3rd, 5th, or
            // 7th occupation (including this card itself), build 1 stable for
            // free. Scans all played cards including the newly placed card.
            let occ_count = u8::try_from(crate::cards::occupation_count(ctx.card_set, ctx.player))
                .unwrap_or(u8::MAX);
            for id in &played {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    if let CardEffect::AfterOccupationBuildStableAtCounts { counts, wood_cost } =
                        effect
                    {
                        if counts.contains(&occ_count) {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            if let Some(cell) = crate::engine::free_stable_site_candidates(
                                ctx.player,
                                crate::cards::StablePlacementScope::AnySite,
                            )
                            .into_iter()
                            .next()
                            {
                                crate::engine::build_free_stable(ctx.player, cell, *wood_cost)?;
                            }
                        }
                    }
                }
            }
            // C107 (Baker): dedicated scan of the newly played card for OnPlayBakeBread, sharing the PendingKind::BakeBread machinery and registered bake gate.
            if ctx.pending.is_none()
                && (crate::engine::can_bake_bread(ctx.player)
                    || crate::baking_capability::can_open_typed_bake_grant(card_set, ctx.player))
            {
                let carries = card_set.definition(new_card_id).is_some_and(|card| {
                    card.effects
                        .iter()
                        .any(|e| matches!(e, CardEffect::OnPlayBakeBread))
                });
                if carries {
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(new_card_id)
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, new_card_id, trigger.event_kind, limit)?;
                    let trigger_space = played_on_space.unwrap_or(crate::model::Space::Lessons);
                    *ctx.pending = Some(PendingDecision::new(
                        0,
                        player,
                        crate::pending::PendingKind::BakeBread {
                            source_card: new_card_id.to_owned(),
                            trigger_space,
                        },
                        String::new(),
                        serde_json::json!({ "card": new_card_id }),
                    ));
                }
            }
            // B025 パン焼き棒 (Bread Paddle): after the owner plays an
            // occupation, the owner may immediately take 1 Bake Bread action.
            // B025 is a minor improvement, so the scan covers the EARLIER
            // played cards only (the new card is an occupation and never
            // carries the effect). Gate on the shared can_bake_bread helper
            // and the single pending slot (A024/B109 precedent): a bake
            // decision is only meaningful when the owner can actually bake,
            // and declining stays the printed "may" via
            // `PendingResolution::BakeBread { confirmed: false }`.
            if ctx.pending.is_none()
                && (crate::engine::can_bake_bread(ctx.player)
                    || crate::baking_capability::can_open_typed_bake_grant(card_set, ctx.player))
            {
                'b025_scan: for id in &played[..owned] {
                    let Some(card) = card_set.definition(id) else {
                        continue;
                    };
                    for effect in &card.effects {
                        if let CardEffect::AfterOccupationBakeBread = effect {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            let trigger_space =
                                played_on_space.unwrap_or(crate::model::Space::Lessons);
                            *ctx.pending = Some(PendingDecision::new(
                                0,
                                player,
                                crate::pending::PendingKind::BakeBread {
                                    source_card: id.clone(),
                                    trigger_space,
                                },
                                String::new(),
                                serde_json::json!({ "card": id, "occupation": new_card_id }),
                            ));
                            break 'b025_scan;
                        }
                    }
                }
            }
        }
    }

    // Phase 4b: After — improvement-play dependent triggers owned by EARLIER
    // played cards. The new card is already last in `played_cards` (the caller
    // ran the zone move), so the scan covers exactly the cards played "before
    // this one".
    // - A109 小商人 (`AfterImprovementPlayedGain`): gated on
    //   `is_improvement_action` ("Major or Minor Improvement" action only;
    //   Issue #390 decision in docs/rule-decisions.md). This excludes
    //   MeetingPlace, FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor,
    //   Lessons/ExtraLessons + PlayOccupation, and card-granted Minor-only
    //   actions.
    // - B049 天秤 (`AfterPlacementGainIfImprovementsEqualOccupations`): fires
    //   whenever a minor improvement is placed, independent of action type.
    if card_set
        .definition(new_card_id)
        .is_some_and(|card| card.kind == crate::cards::CardKind::MinorImprovement)
    {
        // Emit V01 AfterImprovement trigger event for minor improvements.
        // Gated on `is_improvement_action` like A109: the paid cost is only
        // well-defined for the "Major or Minor Improvement" action paths.
        if is_improvement_action {
            if let Some(new_card) = card_set.definition(new_card_id) {
                let paid_cost = crate::cards::payable_costs_with_plan(
                    new_card,
                    ctx.player,
                    extra_food_paid,
                    Some(round),
                    None,
                )
                .unwrap_or_default();
                crate::trigger_phase::emit_after_minor_improvement_event(new_card_id, &paid_cost);
            }
        }
        let played = ctx.player.played_cards.clone();
        let owned = played.len().saturating_sub(1); // exclude the new card
        for id in &played[..owned] {
            let Some(card) = card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                match effect {
                    CardEffect::AfterImprovementPlayedGain { good, amount }
                        if is_improvement_action =>
                    {
                        consume_budget(ctx.event_budget)?;
                        let limit = ctx
                            .card_use_limits
                            .get(id.as_str())
                            .copied()
                            .unwrap_or(u32::MAX);
                        check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                        let p = &mut ctx.player;
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                    }
                    // B049 天秤: after this improvement's zone move, if
                    // the improvements in front and the occupations are
                    // equal (both counts include the new improvement),
                    // gain food.
                    CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                        good,
                        amount,
                    } => {
                        handle_after_placement_gain_if_improvements_equal_occupations(
                            &mut ctx,
                            id,
                            trigger.event_kind,
                            *good,
                            *amount,
                        )?;
                    }
                    _ => {}
                }
            }
        }
    }

    // Phase 4c: After — on-play effects of the newly played card that may
    // pause for a player choice after core play & card-play triggers.
    ctx.pause_permitted = true;
    if let Transition::Paused(decision) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        new_card_id,
        &all_players,
        placements.accumulation_people,
    )? {
        *ctx.pending = Some(*decision);
    }

    // C038 キリスト教 (Christianity): grant each other player amount of good.
    if let Some(card) = card_set.definition(new_card_id) {
        for effect in &card.effects {
            if let CardEffect::OnPlayGainEachOtherPlayer { good, amount } = effect {
                let grants = players
                    .iter()
                    .enumerate()
                    .filter(|(idx, _)| *idx != player)
                    .map(|(idx, p)| {
                        p.supply
                            .get(*good)
                            .checked_add(*amount)
                            .map(|next| (idx, next))
                            .ok_or("resource overflow")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // The single-player phase scan skips multi-seat grants. Charge
                // this effect once, regardless of the number of recipients.
                let limit = card_use_limits
                    .get(new_card_id)
                    .copied()
                    .unwrap_or(u32::MAX);
                consume_budget(event_budget)?;
                check_card_use(card_uses, new_card_id, EventKind::CardPlayed, limit)?;
                for (idx, next) in grants {
                    players[idx].supply.set(*good, next);
                }
            }
        }
    }

    // Update card points for the newly played card before post-play destination handling.
    // This ensures points are added before they might be subtracted for pass-left cards.
    if let Some(card) = card_set.definition(new_card_id) {
        crate::cards::update_card_points_on_play(&mut players[player], card.points)?;
        // E082 不当利得 (Profiteering): the printed post-Day-Laborer
        // building-resource exchange is applied by the owner through
        // `Game::apply_post_space_building_exchanges` (rule, validation and
        // application live in `card_special_ops.rs`). The play path registers
        // that rule here so the exchange works exactly from the play onward;
        // registration is idempotent and never moves the LOG_VERSION=5
        // state hash.
        crate::card_special_ops::register_played_card_special_ops(
            &mut players[player],
            new_card_id,
        );
        crate::alt_action_access::register_played_card_alternative(
            &mut players[player],
            new_card_id,
        );
        let converted = building_resources_converted_to_food_by_card(card);
        if !converted.is_empty()
            && (converted.len() == 1 || !wares_salesman_direct_minor(played_on_space, new_card_id))
        {
            trigger_wares_salesman_for_building_resources(players, card_set, &converted, None);
        }
    }

    // Post-play destination (2016 Lookout: printed "pass left" cards move to
    // the left neighbour's hand after play). Runs after every phase so the
    // card leaves the played area only once its own on-play effects resolved.
    // The shared helper accepts both definition encodings (`post_play` field
    // and the legacy `PostPlayPassLeft` effect), uses the canonical clockwise
    // left-neighbour seat, and adjusts `card_points` atomically.
    if let Some(card) = card_set.definition(new_card_id) {
        // D002, D003 and the B-deck choice cards finish their pending
        // choice before passing left in the normal worker path; other play
        // routes still pass here.
        let b003_offer = card.id == "B003"
            && cards.hands[player].iter().any(|id| {
                card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
            });
        let b009_offer = card.id == "B009"
            && card
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::OnPlayGainOrExchangeAnimal { .. }));
        let deferred =
            matches!(
                played_on_space,
                Some(
                    Space::MeetingPlace
                        | Space::MajorImprovement
                        | Space::FamilyGrowthWithRoom
                        | Space::ModestFamilyGrowth
                )
            ) && (crate::on_play_real_actions::can_defer_dwelling_plan(
                card,
                &players[player],
                card_set,
            ) || crate::on_play_real_actions::can_defer_furrows(card, &players[player])
                || crate::on_play_real_actions::shelter_work_offer(card, &players[player])
                    .is_some()
                || (card.id == "B001"
                    && crate::engine::renovation_offer(
                        &players[player],
                        card_set,
                        "B001",
                        crate::cards::RenovateCost::Normal,
                        None,
                    )
                    .is_some())
                || b003_offer
                || b009_offer);
        let paper_knife = card.id == "A003";
        if paper_knife
            && !placements.granted_paper_knife
            && !crate::paper_knife::worker_play_space(played_on_space)
        {
            return Err("Paper Knife needs its worker-play continuation".into());
        }
        if !deferred && !paper_knife {
            let num_players = players.len();
            let mut move_ctx = CardMoveCtx {
                cards,
                players,
                improvement_market,
            };
            crate::card_zones::handle_post_play_destination(
                &mut move_ctx,
                card_set,
                player,
                new_card_id,
                num_players,
            )?;
        }
    }
    // C095's on-play effect itself acquires a Major Improvement rather than
    // using the normal market action path. Preserve the existing Wares
    // Salesman trigger for acquisitions that convert a building resource to
    // food (notably Basketry converts reed), for every player at the table.
    let builds_major_on_play = card_set.definition(new_card_id).is_some_and(|card| {
        card.effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayBuildMajorImprovement { .. }))
    });
    if builds_major_on_play {
        let acquired: Vec<_> = players[player]
            .improvements
            .iter()
            .skip(improvement_count_before)
            .copied()
            .collect();
        for improvement in acquired {
            trigger_wares_salesman_for_building_resources(
                players,
                card_set,
                building_resources_converted_to_food_by_improvement(improvement),
                None,
            );
            // E156 粘土坑所有者: an on-play major build (A027 窯置き場,
            // C095 雑貨屋) is a 「建設」 for other players' Claypit Owner.
            trigger_claypit_owner_improvement(player, players, &improvement.cost())?;
            // C137 炭焼き: the same on-play build is a 「建設」 event for every
            // seat holding C137, including the builder's own seat.
            trigger_charcoal_burner_for_major(players, improvement)?;
        }
    }
    // E156 粘土坑所有者 (Claypit Owner): playing a minor (or multi-type)
    // improvement whose PRINTED cost includes clay is a 「進歩を出す」
    // event for every OTHER seat holding E156 — the actor's own copy
    // never fires for the actor. Major improvements never ride this
    // branch (they do not enter `played_cards`); they trigger from the
    // shared build hook instead.
    if let Some(new_card) = card_set.definition(new_card_id) {
        if matches!(
            new_card.kind,
            crate::cards::CardKind::MinorImprovement | crate::cards::CardKind::MultiType
        ) {
            let printed_cost = crate::cards::printed_minor_improvement_cost(new_card, round);
            trigger_claypit_owner_improvement(player, players, &printed_cost)?;
            // C137 炭焼き: a played minor/multi-type improvement with the Bake
            // Bread symbol is a 「進歩を出す」 event for every seat holding C137,
            // the actor's own seat included (printed 「あなたも含む」).
            trigger_charcoal_burner_for_minor(players, new_card_id)?;
        }
    }
    Ok(())
}
