//! Transactional rule application. Detail policies live outside this module.
#[cfg(test)]
std::thread_local! {
    static MISSING_HEADLESS_DEFAULT: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

std::thread_local! {
    static B109_PRE_OFFER_VALIDATION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn take_missing_headless_default() -> Option<String> {
    MISSING_HEADLESS_DEFAULT.with(|slot| slot.borrow_mut().take())
}

mod construction;
pub(crate) use construction::{affordable_room_bundle, build_room_bundle};

pub(crate) use construction::available_field;
#[cfg(test)]
pub(crate) use construction::build_room_paid_at_round_preference_with_e123_stack;
pub(crate) use construction::renovation_payment_with_e123_stack;
pub(crate) use construction::room_build_site_available;
use construction::*;
pub(crate) use construction::{
    action_renovation_payment, apply_hammer_crusher_gain, build_free_stable,
    build_room_with_payment, build_room_with_reed_discount,
    build_room_with_reed_discount_for_batch, build_stable_with_clay, build_stable_with_wood,
    can_build_room_with_reed_discount, can_pay_room_with_wood, can_renovate_with_cost,
    check_clay_supports_sites, check_wood_sites, clay_supports_room_quote,
    default_room_build_sites, e087_renovation_quote, free_stable_site_candidates,
    hammer_crusher_before_stone_renovation, hammer_crusher_boosted, hammer_crusher_room_offer,
    renovate_for_action, renovate_for_action_with_e123_stack, renovate_with_cost, renovation_offer,
    renovation_payment_candidate, renovation_payment_candidates, renovation_quote,
    room_build_candidates, room_payment_candidate, room_payment_candidates, room_quote,
    settle_e087_renovation, settle_renovation_decision_with_e123_stack, stable_site_available,
    take_clay_from_cells, work_renovation_quotes, ConstructionQuote, GrantedConstructionPayment,
};
mod fencing;
use fencing::*;
pub use fencing::{
    boundary, find_free_fence_site_for_e149, general_split_candidate, single_cell_pasture,
    split_candidate, split_occupied_candidate,
};
pub(crate) use fencing::{
    build_free_single_cell_pasture, build_free_single_cell_pasture_for_e149,
    build_pastures_at_printed_fence_price, build_pastures_with_plan,
    build_pastures_with_plan_on_space, build_specified_pasture, can_fence,
    can_fence_with_field_discount, fence_edges, free_single_cell_pasture_candidates,
};
pub(crate) mod baking;
pub(crate) use baking::bake_registered_sources;
use baking::*;
pub(crate) use baking::{bake_bread_max, bake_registered_max};
mod animals;
pub(crate) use animals::cook_value as animal_cooking_food;
pub use animals::place_animals;
pub(crate) use animals::rearrange_animals;
use animals::*;
mod anytime;
mod card_hooks;
mod improvements;
mod replay;
mod swagman;
mod types;
mod work;
pub(crate) use improvements::{
    affordable, affordable_with_cards, animal_plan_with_cooked_overflow, buy_major_for_on_play,
    buy_major_improvement, grant_after_improvement_printed_cost_gain,
    grant_animals_after_major_improvement, major_cost, major_improvement_cost_on_space,
    major_improvement_cost_on_space_for_e123, payable_major_cost, payable_major_cost_with_cards,
    schedule_after_major_improvement,
};
use improvements::{
    buy_improvement, buy_improvement_on_space_with_e123_stack, buy_improvement_with_e123_stack,
    buy_major_pair, can_buy, major_cost_with_cards, PurchaseArgs,
};
pub use replay::expected_active_player;
pub use types::*;

use crate::breeding::BreedingPlan;
use crate::card_events::{
    dispatch_play_with_accumulations, dispatch_play_with_accumulations_and_space,
};
use crate::card_stack::{CardStack, CardStackKey};
use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};
use crate::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use crate::model::*;
use crate::pending::Transition;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Result<T> = std::result::Result<T, String>;

// A094 怠惰な種まき (Lazy Sowman) follow-up placement stages, stored per seat in
// `PublicState::a094_followup_stage` and driven by `engine/work.rs`:
//   * idle (0 / absent) — no declined unconditional Sow on this turn;
//   * declined (1) — the owner declined an unconditional Sow on their own
//     turn, so one follow-up placement is owed at the end of that turn;
//   * placing (2) — the follow-up placement turn is open and every action
//     space may be entered, even an occupied one.
pub(crate) const A094_STAGE_IDLE: u8 = 0;
pub(crate) const A094_STAGE_DECLINED: u8 = 1;
pub(crate) const A094_STAGE_PLACING: u8 = 2;

#[cfg(test)]
mod future_round_reservation_tests;

#[cfg(test)]
mod a019_handplow_tests;

#[cfg(test)]
mod b020_chain_float_tests;

pub(crate) fn is_bake_bread_detail(detail: &Detail) -> bool {
    match detail {
        Detail::Sow { bake, .. }
        | Detail::Buy {
            instant_bake: bake, ..
        }
        | Detail::HardworkingMan {
            instant_bake: bake, ..
        }
        | Detail::Renovate {
            instant_bake: bake, ..
        } => *bake > 0,
        Detail::BakeWithSources { baking } => !baking.is_empty(),
        Detail::SubstituteBakeBread => true,
        Detail::SowDetailed { baking, .. }
        | Detail::AgrarianFences { baking, .. }
        | Detail::BuyDetailed {
            instant_baking: baking,
            ..
        }
        | Detail::BuyWithMode {
            instant_baking: baking,
            ..
        }
        | Detail::RenovateDetailed {
            instant_baking: baking,
            ..
        } => !baking.is_empty(),
        Detail::WithCostSubstitution { detail, .. }
        | Detail::WithConstructionPayment { detail, .. } => is_bake_bread_detail(detail),
        _ => false,
    }
}

fn source_baking_detail(
    detail: &Detail,
) -> Option<&[crate::baking_capability::BakingSourceAllocation]> {
    match detail {
        Detail::BakeWithSources { baking } => Some(baking),
        Detail::WithConstructionPayment {
            detail,
            payment: ConstructionPayment::B150MoveToOther { second },
        } => source_baking_detail(detail).or_else(|| source_baking_detail(&second.detail)),
        Detail::WithCostSubstitution { detail, .. }
        | Detail::WithConstructionPayment { detail, .. } => source_baking_detail(detail),
        _ => None,
    }
}

// A097 Freshman: bake fields blanked out so the non-bake portion of
// an accepted replacement action can still execute without baking.
pub(crate) fn a097_replacement_detail(action: &Action) -> Option<Detail> {
    // Only Grain Utilization supports dropping the entire typed bake.
    // C140 can use the same allocation on improvement spaces.
    if action.space != Space::GrainUtilization && source_baking_detail(&action.detail).is_some() {
        return None;
    }
    a097_detail_without_bake(&action.detail)
}

fn a097_detail_without_bake(detail: &Detail) -> Option<Detail> {
    match detail {
        // C140 replaces an improvement step. A097 cannot reconstruct the
        // surrounding action, including mandatory renovation, from this token.
        Detail::SubstituteBakeBread => None,
        Detail::BakeWithSources { .. } => Some(Detail::None),
        Detail::Sow { plantings, .. } => Some(Detail::Sow {
            plantings: plantings.clone(),
            bake: 0,
        }),
        Detail::SowDetailed { plantings, .. } => Some(Detail::SowDetailed {
            plantings: plantings.clone(),
            baking: Vec::new(),
        }),
        Detail::AgrarianFences {
            pastures,
            occupancy,
            plantings,
            fence_first,
            ..
        } => Some(Detail::AgrarianFences {
            pastures: pastures.clone(),
            occupancy: occupancy.clone(),
            plantings: plantings.clone(),
            baking: Vec::new(),
            fence_first: *fence_first,
        }),
        Detail::Buy { improvement, .. } => Some(Detail::Buy {
            improvement: *improvement,
            instant_bake: 0,
        }),
        Detail::BuyDetailed { improvement, .. } => Some(Detail::BuyDetailed {
            improvement: *improvement,
            instant_baking: Vec::new(),
        }),
        Detail::BuyWithMode {
            improvement, mode, ..
        } => Some(Detail::BuyWithMode {
            improvement: *improvement,
            instant_baking: Vec::new(),
            mode: *mode,
        }),
        Detail::Renovate {
            bonus_improvement,
            pastures,
            ..
        } => Some(Detail::Renovate {
            bonus_improvement: *bonus_improvement,
            instant_bake: 0,
            pastures: pastures.clone(),
        }),
        Detail::RenovateDetailed {
            bonus_improvement,
            purchase_mode,
            pastures,
            occupancy,
            ..
        } => Some(Detail::RenovateDetailed {
            bonus_improvement: *bonus_improvement,
            instant_baking: Vec::new(),
            purchase_mode: *purchase_mode,
            pastures: pastures.clone(),
            occupancy: occupancy.clone(),
        }),
        Detail::HardworkingMan {
            rooms,
            improvement,
            mode,
            ..
        } => Some(Detail::HardworkingMan {
            rooms: rooms.clone(),
            improvement: *improvement,
            instant_bake: 0,
            mode: *mode,
        }),
        Detail::WithCostSubstitution { detail, plan } => {
            a097_detail_without_bake(detail).map(|inner| Detail::WithCostSubstitution {
                detail: Box::new(inner),
                plan: plan.clone(),
            })
        }
        Detail::WithConstructionPayment { detail, payment } => a097_detail_without_bake(detail)
            .map(|inner| Detail::WithConstructionPayment {
                detail: Box::new(inner),
                payment: payment.clone(),
            }),
        other => Some(other.clone()),
    }
}

fn group_occupied(used: &BTreeSet<Space>, players: usize) -> bool {
    used.iter().any(|s| s.additional_for(players))
}

pub(crate) fn wood_sow_cells(p: &Player) -> impl Iterator<Item = usize> + '_ {
    p.card_fields
        .iter()
        .enumerate()
        .filter(|(_, field)| {
            // D075 樹木畑 and E068 サクランボ果樹園: wood-only card fields
            // sown like grain keep Sow available while the owner holds wood.
            matches!(field.spec.card_id.as_str(), "D075" | "E068") && p.supply.wood > 0
        })
        .flat_map(|(index, field)| {
            field
                .slots
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot.is_none())
                .map(move |(slot, _)| card_field_sow_cell(index, slot))
        })
}

pub(crate) fn stone_sow_cells(p: &Player) -> impl Iterator<Item = usize> + '_ {
    p.card_fields
        .iter()
        .enumerate()
        .filter(|(_, field)| {
            // E080 石の庭: the stone-only card field sown like vegetables
            // keeps Sow available while the owner holds stone.
            field.spec.card_id == "E080" && p.supply.stone > 0
        })
        .flat_map(|(index, field)| {
            field
                .slots
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot.is_none())
                .map(move |(slot, _)| card_field_sow_cell(index, slot))
        })
}

pub(crate) fn can_sow(p: &Player) -> bool {
    if wood_sow_cells(p).next().is_some() || stone_sow_cells(p).next().is_some() {
        return true;
    }
    if (p.supply.grain > 0 || p.supply.vegetable > 0)
        && p.pastures.iter().any(|pasture| p.can_sow_b072(pasture))
    {
        return true;
    }
    p.farm.iter().enumerate().any(|(i, cell)| {
        matches!(
            cell.tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ) && (p.supply.vegetable > 0
            || (p.supply.grain > 0 && !p.vegetable_only_fields.contains(&i)))
    }) || p.card_fields.iter().any(|cf| {
        // E072 アーティチョーク畑: played cards that ARE fields are normal sow
        // targets too, so an empty card-field slot keeps Sow available exactly
        // like an empty farmyard field.
        cf.empty_slots() > 0
            && (p.supply.vegetable > 0
                && cf.allows_crop(crate::card_field::CardFieldCrop::Vegetable)
                || p.supply.grain > 0 && cf.allows_crop(crate::card_field::CardFieldCrop::Grain))
    })
}
pub(super) fn can_exchange_fireplace_for(p: &Player, i: Improvement) -> bool {
    i.is_cooking()
        && matches!(i, Improvement::Hearth4 | Improvement::Hearth5)
        && p.improvements
            .iter()
            .any(|c| matches!(c, Improvement::Fireplace2 | Improvement::Fireplace3))
}

pub(crate) fn can_bake_bread(p: &Player) -> bool {
    can_bake(p)
}

pub(crate) fn can_bake_registered(set: &crate::cards::CardSet, p: &Player) -> bool {
    baking::can_bake_registered(set, p)
}

pub(crate) fn can_buy_major_item(p: &Player, item: Improvement, market: &[Improvement]) -> bool {
    market.contains(&item)
        && (affordable(p, item)
            || item.is_cooking()
                && matches!(item, Improvement::Hearth4 | Improvement::Hearth5)
                && p.improvements
                    .iter()
                    .any(|c| matches!(c, Improvement::Fireplace2 | Improvement::Fireplace3)))
}

/// C158 reads the board as it stands before this placement, including wood
/// tokens placed on a different kind of accumulation space by an effect.
pub(crate) fn campaigner_income(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    public: &PublicState,
) -> u32 {
    if !p.played_cards.iter().any(|id| id == "C158") {
        return 0;
    }
    let Some((minimum, food)) = defs.iter().find(|card| card.id == "C158").and_then(|card| {
        card.effects.iter().find_map(|effect| match effect {
            crate::cards::CardEffect::BeforeWorkerGainIfAccumulatedWood { minimum, food } => {
                Some((*minimum, *food))
            }
            _ => None,
        })
    }) else {
        return 0;
    };
    let seats = public.players.len();
    let native = public
        .accumulations
        .iter()
        .filter(|(space, _)| {
            space
                .accumulation_for(seats)
                .is_some_and(|(good, _)| good == Good::Wood)
        })
        .map(|(_, amount)| u64::from(*amount));
    let extra = public
        .space_extra_goods
        .iter()
        .filter(|(space, _)| space.is_accumulation_space(seats, true))
        .map(|(_, tokens)| u64::from(tokens.get(&Good::Wood).copied().unwrap_or_default()));
    if native.chain(extra).sum::<u64>() >= u64::from(minimum) {
        food
    } else {
        0
    }
}

/// A126 熟練職人 (Master Workman) reads the board as it stands before this
/// placement: the gain only applies when the used space is the round card
/// revealed in one of the definition's rounds (1-based reveal order, so
/// `public.revealed[i]` is the round `i+1` card, exactly like
/// `used_space_is_revealed_in`). The four definition rows have disjoint
/// round lists, so at most one matches a placement.
pub(crate) fn workman_placement_gain(
    defs: &[crate::cards::CardDefinition],
    p: &Player,
    public: &PublicState,
    space: Space,
) -> Option<(Good, u32)> {
    if !p.played_cards.iter().any(|id| id == "A126") {
        return None;
    }
    let slot = crate::action_timing_ops::revealed_round_space_index(&public.revealed, space)?;
    defs.iter()
        .find(|card| card.id == "A126")?
        .effects
        .iter()
        .find_map(|effect| match effect {
            crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds {
                rounds,
                good,
                amount,
            } if rounds.contains(&slot) => Some((*good, *amount)),
            _ => None,
        })
}

pub(crate) fn stock_protector_income(
    definitions: &[crate::cards::CardDefinition],
    player: &Player,
    space: Space,
) -> u32 {
    if space != Space::Fencing || !player.played_cards.iter().any(|id| id == "B094") {
        return 0;
    }
    definitions
        .iter()
        .find(|c| c.id == "B094")
        .and_then(|c| {
            c.effects.iter().find_map(|e| match e {
                crate::cards::CardEffect::StockProtectorFencing { wood } => Some(*wood),
                _ => None,
            })
        })
        .unwrap_or(0)
}

pub(crate) fn knapper_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
) -> u32 {
    if !player.played_cards.iter().any(|id| id == "A124") {
        return 0;
    }
    defs.iter()
        .find(|card| card.id == "A124")
        .and_then(|card| {
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds {
                    rounds,
                    good: Good::Stone,
                    amount,
                } if rounds.iter().any(|&slot| {
                    slot.checked_sub(1)
                        .and_then(|index| public.revealed.get(usize::from(index)))
                        .is_some_and(|card| Space::from(*card) == space)
                }) =>
                {
                    Some(*amount)
                }
                _ => None,
            })
        })
        .unwrap_or_default()
}

pub(crate) fn outrider_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
) -> u32 {
    if public
        .revealed
        .last()
        .is_none_or(|card| Space::from(*card) != space)
        || !player.played_cards.iter().any(|id| id == "C160")
    {
        return 0;
    }
    defs.iter()
        .find(|card| card.id == "C160")
        .and_then(|card| {
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::BeforeWorkerGainIfMostRecentRoundCard {
                    good: Good::Grain,
                    amount,
                } => Some(*amount),
                _ => None,
            })
        })
        .unwrap_or_default()
}

/// Seats holding a played D139 Chairman whose definition carries the
/// `D139Chairman` interrupt kind. D139 is a single physical card, so a real
/// game has at most one such seat; the scan nevertheless reports every
/// qualifying seat so previews and the commit path agree on custom sets.
pub(crate) fn d139_owner_seats(
    defs: &[crate::cards::CardDefinition],
    public: &PublicState,
) -> Vec<usize> {
    use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;
    let Some(definition) = defs.iter().find(|card| card.id == "D139") else {
        return Vec::new();
    };
    let is_chairman = definition.effects.iter().any(|effect| {
        matches!(
            effect,
            crate::cards::CardEffect::OtherPlayerInterruptCard { kind }
                if *kind == OtherPlayerInterruptCardKind::D139Chairman
        )
    });
    if !is_chairman {
        return Vec::new();
    }
    public
        .players
        .iter()
        .enumerate()
        .filter(|(_, player)| player.played_cards.iter().any(|id| id == "D139"))
        .map(|(seat, _)| seat)
        .collect()
}

/// D139 議長 (Chairman) pre-action gain for the acting player: before a
/// Meeting Place use resolves, the acting player gains 1 food whenever any
/// seat holds the played Chairman (their own Chairman when they are the
/// owner, another seat's Chairman otherwise). The non-acting owner's gain
/// is committed by `grant_placement_income`, which reads the same owner
/// scan, so preview and commit cannot disagree.
pub(crate) fn d139_chairman_income(
    defs: &[crate::cards::CardDefinition],
    public: &PublicState,
    space: Space,
) -> u32 {
    if space != Space::MeetingPlace {
        return 0;
    }
    u32::from(!d139_owner_seats(defs, public).is_empty())
}

fn b120_sweep_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
) -> u32 {
    use crate::action_timing_ops::{
        is_adjacent_to_most_recent_round_space, ActionSpaceCondition, ActionTimingEffect,
        ActionTimingPhase, ActionTimingRule,
    };
    use crate::cards::{CardEffect, PassiveRule};
    if !player.played_cards.iter().any(|id| id == "B120") {
        return 0;
    }
    let Some(card) = defs.iter().find(|card| card.id == "B120") else {
        return 0;
    };
    for effect in &card.effects {
        if let CardEffect::Passive {
            rule:
                PassiveRule::ActionTiming(ActionTimingRule {
                    phase: ActionTimingPhase::BeforeWorkerSpace,
                    condition: ActionSpaceCondition::AdjacentToMostRecentRoundSpace(layout),
                    effect:
                        ActionTimingEffect::GainGood {
                            good: Good::Clay,
                            amount,
                        },
                    optional: false,
                    ..
                }),
        } = effect
        {
            if is_adjacent_to_most_recent_round_space(&public.revealed, space, *layout) {
                return *amount;
            }
        }
    }
    0
}

/// One list of the guaranteed pre-placement gains, for both payment previews
/// and actual payment. A missing space means only unconditional placement
/// income is available.
pub(crate) fn placement_income(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Option<Space>,
) -> [(&'static str, Good, u32); 7] {
    let (workman_good, workman_amount) = space
        .and_then(|space| workman_placement_gain(defs, player, public, space))
        .unwrap_or((Good::Wood, 0));
    [
        ("C158", Good::Food, campaigner_income(defs, player, public)),
        (
            "A124",
            Good::Stone,
            space.map_or(0, |space| knapper_income(defs, player, public, space)),
        ),
        (
            "C160",
            Good::Grain,
            space.map_or(0, |space| outrider_income(defs, player, public, space)),
        ),
        (
            "B094",
            Good::Wood,
            space.map_or(0, |space| stock_protector_income(defs, player, space)),
        ),
        ("A126", workman_good, workman_amount),
        (
            "B120",
            Good::Clay,
            space.map_or(0, |s| b120_sweep_income(defs, player, public, s)),
        ),
        (
            "D139",
            Good::Food,
            space.map_or(0, |space| d139_chairman_income(defs, public, space)),
        ),
    ]
}

pub(crate) fn checked_placement_payer<'a>(
    defs: &[crate::cards::CardDefinition],
    player: &'a Player,
    public: &PublicState,
    space: Option<Space>,
) -> Option<std::borrow::Cow<'a, Player>> {
    let mut payer = std::borrow::Cow::Borrowed(player);
    for (_, good, amount) in placement_income(defs, player, public, space) {
        if amount == 0 {
            continue;
        }
        let total = payer.supply.get(good).checked_add(amount)?;
        payer.to_mut().supply.set(good, total);
    }
    Some(payer)
}

pub(crate) fn placement_payer<'a>(
    defs: &[crate::cards::CardDefinition],
    player: &'a Player,
    public: &PublicState,
    space: Option<Space>,
) -> std::borrow::Cow<'a, Player> {
    checked_placement_payer(defs, player, public, space)
        .unwrap_or(std::borrow::Cow::Borrowed(player))
}

/// If `player` owns E105 開拓者 (Pioneer) (or any card carrying
/// `BeforeWorkerChoiceAndGainIfMostRecentRoundCard`) AND `space` is the
/// action space of the most recently revealed round card, returns the
/// fixed bonus `(Good, u32)` and the offered flat good options `(Good, u32)`.
///
/// B023 separation (review hold on PR #3688): only round cards revealed by
/// the ordinary preparation phase count here, i.e. `public.revealed.last()`.
/// The B023 最終章 owner-private early round-14 space (round < 14) is never
/// pushed into `public.revealed` (the invariant `revealed.len() == round`
/// holds on main, see `Game::space_pool`), so entering that private space
/// does NOT trigger this choice yet. Whether the privately revealed card
/// counts as "most recently revealed" is an unresolved ruling tracked in
/// `docs/rule-decisions.md` (E105 section) and
/// `data/bga-card-specs/E105.json`; it must not be guessed here. In round
/// 14 the same space is revealed normally, becomes `revealed.last()`, and
/// triggers through this ordinary path.
pub(crate) fn pre_worker_most_recent_round_choice(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
) -> Option<(String, Vec<crate::cards::ChoiceGainOption>, Good, u32)> {
    let latest = public.revealed.last()?;
    if Space::from(*latest) != space {
        return None;
    }
    for id in &player.played_cards {
        let Some(def) = defs.iter().find(|card| card.id == *id) else {
            continue;
        };
        for effect in &def.effects {
            if let crate::cards::CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard {
                options,
                bonus_good,
                bonus_amount,
            } = effect
            {
                let flat_options: Vec<crate::cards::ChoiceGainOption> = options
                    .iter()
                    .filter(|opt| opt.per_animal.is_none())
                    .cloned()
                    .collect();
                if !flat_options.is_empty() {
                    return Some((id.clone(), flat_options, *bonus_good, *bonus_amount));
                }
            }
        }
    }
    None
}

/// Candidate projected payers for entering `space`: normally just the
/// guaranteed `placement_payer`, plus one projected payer per offered
/// building-resource option (each carrying the fixed bonus good) when
/// E105's `BeforeWorkerChoiceAndGainIfMostRecentRoundCard` triggers on `space`.
pub(crate) fn candidate_placement_payers<'a>(
    defs: &[crate::cards::CardDefinition],
    player: &'a Player,
    public: &PublicState,
    space: Space,
) -> Vec<std::borrow::Cow<'a, Player>> {
    let base = placement_payer(defs, player, public, Some(space));
    let Some((_, options, bonus_good, bonus_amount)) =
        pre_worker_most_recent_round_choice(defs, player, public, space)
    else {
        return vec![base];
    };
    let mut candidates = Vec::with_capacity(options.len());
    for opt in options {
        let (good, amount) = (opt.good, opt.amount);
        let mut projected = base.as_ref().clone();
        let Some(after_bonus) = projected.supply.get(bonus_good).checked_add(bonus_amount) else {
            continue;
        };
        let Some(after_choice) = projected.supply.get(good).checked_add(amount) else {
            continue;
        };
        projected.supply.set(bonus_good, after_bonus);
        projected.supply.set(good, after_choice);
        candidates.push(std::borrow::Cow::Owned(projected));
    }
    if candidates.is_empty() {
        vec![base]
    } else {
        candidates
    }
}

/// Returns true if `predicate` holds for at least one candidate payer entering `space`.
pub(crate) fn any_placement_payer(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &PublicState,
    space: Space,
    predicate: impl Fn(&Player) -> bool,
) -> bool {
    candidate_placement_payers(defs, player, public, space)
        .iter()
        .any(|payer| predicate(payer.as_ref()))
}

/// Wrapper for `construction::can_renovate_with_cost` with a distinct name
/// used by the `on_play_real_actions` module.
pub(crate) fn can_renovate_player_with_cost(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> bool {
    can_renovate_with_cost(p, cost_mode, target_house)
}

/// Wrapper for `construction::renovate_with_cost` with a distinct name
/// used by the `on_play_real_actions` module.
pub(crate) fn renovate_player_with_cost(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> Result<()> {
    renovate_with_cost(p, cost_mode, target_house)
}

mod site_manager;

/// A preview settles the same optional play on a disposable clone. Committed
/// work always records the pause, even when the headless caller will choose
/// the default immediately.
#[derive(Clone, Copy)]
pub(crate) enum PostWorkMode<'a> {
    Commit(bool),
    /// E010 acts with an existing person's placement ordinal.
    Relocated(u8, bool),
    HarvestPreview {
        fireplace_choice: Option<usize>,
        site_manager_choice: Option<(usize, &'a [BakeAllocation])>,
        paid_plow: Option<&'a [usize]>,
    },
}

#[derive(Clone, Copy)]
pub(super) enum WorkResolution {
    Live { allow_pause: bool },
    LiveWebRoundBoundary,
    ReplayPaused { offer_trigger_order: bool },
    ReplayWebWaresSalesman,
    ReplayWebC167,
    ReplayComplete,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PostWorkStamp {
    None,
    B060,
    Default,
    WebWaresSalesman,
    WebC167,
}

impl PostWorkStamp {
    fn from_headless(space: Space, pending: &crate::pending::PendingDecision) -> Self {
        if space == Space::Fishing && pending.is_b060_fishing_offer() {
            Self::B060
        } else if crate::paper_knife::web_offer(pending).is_some()
            || (pending
                .context
                .get(crate::card_events::BYPASSED_TRIGGER_ORDER)
                == Some(&serde_json::Value::Bool(true))
                && pending.headless_default_resolution().is_some())
        {
            Self::Default
        } else {
            Self::None
        }
    }

    fn marker(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::B060 => Some("headless_b060_fishing"),
            Self::Default => Some("headless_post_work"),
            Self::WebWaresSalesman => Some("web_wares_salesman"),
            Self::WebC167 => Some("web_c167"),
        }
    }
}

impl Game {
    fn can_use_hardworking_man(&self, player: usize) -> bool {
        let me = &self.public.players[player];
        me.played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|def| {
                def.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::HardworkingManPersonalSpace
                        }
                    )
                })
            })
        }) && self
            .public
            .players
            .iter()
            .enumerate()
            .all(|(i, other)| i == player || other.rooms() > me.rooms())
    }

    fn can_use_pioneering_spirit(&self, player: usize) -> bool {
        self.card_set.enabled()
            && self.public.players.get(player).is_some_and(|p| {
                crate::d023_pioneering_spirit_ops::usable_by_owner(p, self.public.round)
            })
            && !self.public.used.contains(&Space::PioneeringSpirit)
    }

    /// Spaces that exist on the board for the current mode/round, before the
    /// unused/extra-exclusivity and per-space rule filters are applied.
    fn space_pool(&self) -> Vec<Space> {
        let players = self.config.players;
        let mut list = Space::regular_for(players);
        if self.card_set.enabled() {
            list.push(Space::Lessons);
            if players >= 3 {
                list.push(Space::ExtraLessons);
                if self.can_use_hardworking_man(self.public.active_player) {
                    list.push(Space::HardworkingMan);
                }
            }
        }
        list.extend(self.public.revealed.iter().copied().map(Space::from));
        // B023 最終章: the owner may use round 14's action space early while
        // the round card is still in the owner's area; other players gain
        // access only when round 14 reveals it to the board.
        if self.card_set.enabled()
            && self.public.round < 14
            && self.public.players[self.public.active_player]
                .played_cards
                .iter()
                .any(|id| id == "B023")
            && !list.contains(&Space::FarmRedevelopment)
        {
            list.push(Space::FarmRedevelopment);
        }
        list.extend(self.public.card_action_spaces.registered_spaces());
        if self.card_set.enabled()
            && (crate::card_action_space_ops::a162_gap_open(
                &self.public,
                self.public.active_player,
            ) || self.a162_bassinet_share_allowed(self.public.active_player))
        {
            list.push(Space::ForestClayGap);
        }
        if self.can_use_pioneering_spirit(self.public.active_player) {
            list.push(Space::PioneeringSpirit);
        }
        if self.config.additional_action_space_enabled {
            list.extend(Space::extra_for(players));
        }
        list
    }

    pub(crate) fn card_action_board(&self) -> crate::card_action_space_ops::BoardOccupancySnapshot {
        crate::card_action_space_ops::BoardOccupancySnapshot {
            forest_occupied: self.public.used.contains(&Space::Forest),
            clay_pit_occupied: self.public.used.contains(&Space::ClayPit),
        }
    }

    /// Canonicalize only declaration-based card spaces. The returned action
    /// uses the ordinary worker protocol; legacy registry-only actions are
    /// returned as `None` so their recorded protocol remains untouched.
    pub(crate) fn canonical_typed_action(&self, action: &Action) -> Result<Option<Action>> {
        let Some((space, _card_id)) = self.typed_card_action(action)? else {
            return Ok(None);
        };
        Ok(Some(Action {
            space,
            detail: match &action.detail {
                Detail::CardActionSpaceChoice { .. } => action.detail.clone(),
                _ => Detail::None,
            },
        }))
    }

    /// Resolve only the new typed card-space protocol. Legacy registry-only
    /// actions return `None` and continue through their original path.
    pub(crate) fn typed_card_action(&self, action: &Action) -> Result<Option<(Space, String)>> {
        if let Detail::UseCardActionSpace { card_id } = &action.detail {
            let Some(space) = self.public.card_action_spaces.space_for_card(card_id) else {
                return Ok(None);
            };
            if !space.is_card_action_space() {
                return Ok(None);
            }
            if action.space != space && action.space != Space::MeetingPlace {
                return Err(format!(
                    "card action space {card_id} requires {space:?}, not {:?}",
                    action.space
                ));
            }
            return Ok(Some((space, card_id.clone())));
        }
        if action.detail.card_space_choice().is_some() && !action.space.is_card_action_space() {
            return Err("exchange requires a card space".into());
        }
        if action.space.is_card_action_space() {
            if !matches!(
                action.detail,
                Detail::None | Detail::CardActionSpaceChoice { .. }
            ) {
                return Err("invalid card space detail".into());
            }
            let card_id = action
                .space
                .card_action_space_id()
                .expect("typed card space has a card ID")
                .to_string();
            if self.public.card_action_spaces.space_for_card(&card_id) != Some(action.space) {
                return Err(format!("unknown card action space {card_id}"));
            }
            return Ok(Some((action.space, card_id)));
        }
        Ok(None)
    }

    /// Whether the actor can currently place on a typed card space. Payment
    /// and access are checked without mutating state, so legal-action
    /// enumeration cannot advertise an unaffordable placement.
    pub(crate) fn card_space_available_for(&self, space: Space, player: usize) -> bool {
        let Some(card_id) = space.card_action_space_id() else {
            return false;
        };
        if self.public.card_action_spaces.space_for_card(card_id) != Some(space)
            || self.public.used.contains(&space)
            || self
                .public
                .space_occupants
                .get(&space)
                .copied()
                .unwrap_or(0)
                > 0
        {
            return false;
        }
        self.public
            .card_action_spaces
            .can_use_space(
                card_id,
                player,
                &self.public.players[player].supply,
                &self.card_action_board(),
            )
            .is_ok()
    }

    /// Resume checks happen after a post-work pause may already have paid the
    /// toll. Check identity, occupancy and access only; the core execution
    /// remains the sole place that validates and charges a new payment.
    pub(crate) fn card_space_enterable_for_resume(&self, space: Space, player: usize) -> bool {
        let Some(card_id) = space.card_action_space_id() else {
            return false;
        };
        if self.public.card_action_spaces.space_for_card(card_id) != Some(space)
            || self.public.used.contains(&space)
            || self
                .public
                .space_occupants
                .get(&space)
                .copied()
                .unwrap_or(0)
                > 0
        {
            return false;
        }
        self.public
            .card_action_spaces
            .can_enter_space(card_id, player, &self.card_action_board())
            .is_ok()
    }

    pub(crate) fn card_space_can_use(&self, space: Space, player: usize) -> bool {
        let Some(card_id) = space.card_action_space_id() else {
            return false;
        };
        self.public
            .card_action_spaces
            .can_use_space(
                card_id,
                player,
                &self.public.players[player].supply,
                &self.card_action_board(),
            )
            .is_ok()
    }

    pub(crate) fn validate_typed_card_space(
        &self,
        player: usize,
        space: Space,
        card_id: &str,
        choice: Option<usize>,
    ) -> Result<()> {
        if !self.card_space_enterable_for_resume(space, player) {
            return Err(format!("card action space {card_id} is not available"));
        }
        self.public
            .card_action_spaces
            .can_use_space_with_choice(
                card_id,
                player,
                &self.public.players[player].supply,
                &self.card_action_board(),
                choice,
            )
            .map_err(|e| format!("{e:?}"))
    }

    /// Structurally available spaces: revealed, unused, and not blocked by the
    /// mutually exclusive extra-space rule. This deliberately ignores whether a
    /// candidate generator can produce a detail, so the rule engine accepts
    /// every legal detail, including ones the default policies would never
    /// propose. Detail-level legality is enforced by `execute_work` and the
    /// final `validate` invariant check in the transactional apply path.
    pub fn available_spaces(&self) -> Vec<Space> {
        if self.public.finished || self.pending.is_some() {
            return vec![];
        }
        self.available_spaces_for_resume()
    }

    /// Same space filter as [`Self::available_spaces`] but WITHOUT the
    /// `pending.is_some()` short-circuit. The resume legality re-check runs
    /// while the decision is still stored, so it needs the revealed/unused/
    /// mutual-exclusion filter on its own (Issue #268 R2-P1-1).
    pub(crate) fn available_spaces_for_resume(&self) -> Vec<Space> {
        self.available_spaces_with_sharing(|_| false)
    }

    /// Additional sharing permissions only affect the occupancy gate. Keep the
    /// board, per-player restrictions and card-space access checks in one place.
    pub(crate) fn available_spaces_with_sharing(
        &self,
        may_share: impl Fn(Space) -> bool,
    ) -> Vec<Space> {
        if self.public.finished {
            return vec![];
        }
        let players = self.config.players;
        let mut list = self.space_pool();
        list.retain(|&s| self.lasso_allows(self.public.active_player, Some(s)));
        // D050 対外援助 (Foreign Aid): the owner cannot use the action
        // spaces revealed in rounds 12-14.
        list.retain(|&s| !self.round_action_space_forbidden(self.public.active_player, s));
        list.retain(|&s| {
            !(matches!(
                s,
                Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom | Space::ModestFamilyGrowth
            ) && self.e155_family_growth_blocked(self.public.active_player))
        });
        list.retain(|&s| {
            if s.is_card_action_space() {
                return self.card_space_available_for(s, self.public.active_player);
            }
            (!self.public.used.contains(&s)
                || may_share(s)
                || (s == Space::ForestClayGap
                    && self.a162_bassinet_share_allowed(self.public.active_player))
                // D024: while the 4th person of a declared simultaneous
                // pair is pending, the 3rd person's space stays available
                // to its owner even though it is already used.
                || self.c150_shared_space(self.public.active_player) == Some(s)
                || self.a130_shared_space(self.public.active_player) == Some(s)
                || self.d024_second_placement_space(self.public.active_player) == Some(s))
                && !(s.additional_for(players) && group_occupied(&self.public.used, players))
                && crate::cards::per_card_generated::b138::can_use_space(
                    &self.card_set,
                    &self.public,
                    players,
                    self.public.active_player,
                    s,
                )
                && crate::cards::per_card_generated::c051::can_use_space(
                    &self.card_set,
                    &self.public,
                    self.public.active_player,
                    s,
                )
        });
        list
    }

    /// Candidate-narrowed listing used by AI policies. It is a subset of
    /// `available_spaces` and must not be used to define legal action sets.
    pub fn legal_spaces(&self) -> Vec<Space> {
        if self.public.finished {
            return vec![];
        }
        let payer = placement_payer(
            &self.card_set.definitions,
            &self.public.players[self.public.active_player],
            &self.public,
            None,
        );
        let me = payer.as_ref();
        let players = self.config.players;
        let mut list = self.available_spaces();
        let hand = &self.cards.hands[self.public.active_player];
        let own_cards = hand
            .iter()
            .filter_map(|id| self.card_set.definition(id))
            .collect::<Vec<_>>();
        let occupations = me
            .played_cards
            .iter()
            .filter(|id| {
                self.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
            })
            .count();
        let play_context = crate::cards::CardPlayContext::for_seat(
            &self.card_set.definitions,
            &self.public,
            self.public.active_player,
        );
        let minor_affordable = |payer: &Player| {
            own_cards.iter().any(|c| {
                // MultiType (D025) rides the minor-improvement channel only.
                matches!(
                    c.kind,
                    crate::cards::CardKind::MinorImprovement | crate::cards::CardKind::MultiType
                ) && crate::cards::can_play_in_context(&self.card_set, c, payer, play_context, 0)
                    && self.engine_card_prereqs_met(c, self.public.active_player)
            })
        };
        let round_space_payers = |space| {
            let mut payers = candidate_placement_payers(
                &self.card_set.definitions,
                &self.public.players[self.public.active_player],
                &self.public,
                space,
            );
            for payer in &mut payers {
                // C112 can supply the first grain for the action being selected.
                if matches!(space, Space::GrainUtilization | Space::Cultivation)
                    && me.supply.food > 0
                    && payer.supply.grain == 0
                    && me.played_cards.iter().any(|id| id == "C112")
                {
                    payer.to_mut().supply.grain = 1;
                }
            }
            payers
        };
        // Check for A025 (Bassinet) and A026 (Sleeping Corner) passive effects.
        let has_bassinet = self.player_has_passive(
            self.public.active_player,
            crate::cards::PassiveRule::BassinetFirstOccupied,
        );
        // A025 Bassinet: at most one space per round — the first
        // non-accumulating space used CHRONOLOGICALLY this work phase, while
        // it is occupied by exactly one person. The owner may enter that space
        // even though it is already used.
        let bassinet_target = if has_bassinet && !me.bassinet_first_occupied_used {
            self.bassinet_first_shared_space(self.public.active_player)
        } else {
            None
        };
        // A026 Sleeping Corner: either "Wish for Children" space —
        // FamilyGrowthWithRoom ("Basic Wish for Children", room required) or
        // FamilyGrowthNoRoom ("Urgent Wish for Children", without room; the
        // printed 「子供がほしい」のアクションスペースはすべて, confirmed by
        // BGA Bug #69857 via the PR #774 card audit). ModestFamilyGrowth is
        // an engine-specific extra action space and remains excluded. The
        // single occupant must be ANOTHER player (occupied_by_others: true)
        // — re-entering a space the owner's own worker occupies is the base
        // rule's double use.
        let sleeping_corner_space = |space: Space| {
            me.has_sleeping_corner
                && matches!(
                    space,
                    Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom
                )
                && self
                    .public
                    .space_occupants
                    .get(&space)
                    .copied()
                    .unwrap_or(0)
                    == 1
                && self.public.space_occupant_owner.get(&space).copied()
                    != Some(self.public.active_player)
        };
        // C129 二人目の配偶者 (Second Spouse): the owner may enter the Urgent
        // Wish for Children space (FamilyGrowthNoRoom, rounds 12-13) when it
        // is occupied by exactly one other player's first person of the round
        // and the owner has no person there.
        let c129_target = self
            .c129_can_share_urgent_wish(self.public.active_player)
            .then_some(Space::FamilyGrowthNoRoom);
        let sleeping_fgwr = sleeping_corner_space(Space::FamilyGrowthWithRoom)
            .then_some(Space::FamilyGrowthWithRoom);
        let sleeping_fgno =
            sleeping_corner_space(Space::FamilyGrowthNoRoom).then_some(Space::FamilyGrowthNoRoom);
        // Already-used spaces this player may still enter this round via
        // A025/A026/C129.
        for target in [bassinet_target, sleeping_fgwr, sleeping_fgno, c129_target]
            .into_iter()
            .flatten()
        {
            if !list.contains(&target) {
                list.push(target);
            }
        }
        // B151 小百姓: every USED space except the Meeting Place is enterable
        // while the owner lives in a 2-room wooden house — add them back so
        // the AI candidates see them (the apply gate accepts them through
        // `passive_shared_space_allowed`).
        let little_peasant_open = self.little_peasant_active(self.public.active_player);
        if little_peasant_open {
            for s in self.space_pool() {
                if s != Space::MeetingPlace
                    && self.public.used.contains(&s)
                    && !(s.additional_for(players) && group_occupied(&self.public.used, players))
                    && !list.contains(&s)
                {
                    list.push(s);
                }
            }
        }
        // Occupation ignore (A028/B158/E021/E150/A114/etc.): add spaces that are
        // enterable via passive occupation-ignore rules.
        for s in self.space_pool() {
            if self.public.used.contains(&s)
                && !(s.additional_for(players) && group_occupied(&self.public.used, players))
                && self.occupancy_ignore_allowed(self.public.active_player, s)
                && !list.contains(&s)
            {
                list.push(s);
            }
        }
        list.retain(|&s| {
            if !self.lasso_allows(self.public.active_player, Some(s)) {
                return false;
            }
            // D050 対外援助: the share/ignore re-adds above must not reopen
            // the round 12-14 spaces to their owner.
            if self.round_action_space_forbidden(self.public.active_player, s) {
                return false;
            }
            if matches!(
                s,
                Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom | Space::ModestFamilyGrowth
            ) && self.e155_family_growth_blocked(self.public.active_player)
            {
                return false;
            }
            if s.is_card_action_space() {
                return self.card_space_available_for(s, self.public.active_player)
                    && self.card_space_can_use(s, self.public.active_player);
            }
            if !crate::cards::per_card_generated::b138::can_use_space(
                &self.card_set,
                &self.public,
                players,
                self.public.active_player,
                s,
            ) {
                return false;
            }
            // C051 漁網: a non-owner who cannot pay the Fishing toll may not use it.
            if !crate::cards::per_card_generated::c051::can_use_space(
                &self.card_set,
                &self.public,
                self.public.active_player,
                s,
            ) {
                return false;
            }
            let occupied = self.public.space_occupants.get(&s).copied().unwrap_or(0);
            let is_accumulating = s.accumulation_for(players).is_some();
            // A025 Bassinet: only the first qualifying space is enterable.
            let bassinet_allows = Some(s) == bassinet_target && !is_accumulating && occupied == 1;
            // A026 Sleeping Corner: either Wish-for-Children space with one
            // other occupant.
            let sleeping_corner_allows = sleeping_corner_space(s);
            // C129 Second Spouse: Urgent Wish for Children shared with another
            // player's first person of the round, rounds 12-13.
            let c129_allows = Some(s) == c129_target;
            // B151 小百姓: any used space except the Meeting Place.
            let little_peasant_allows = little_peasant_open && s != Space::MeetingPlace;
            let occ_ignore_allows = self.occupancy_ignore_allowed(self.public.active_player, s);
            // D024: the 3rd person's own space re-opens for the 4th person
            // of a declared simultaneous pair.
            let d024_allows =
                self.d024_second_placement_space(self.public.active_player) == Some(s);
            // A130 ママっ子: once per round, the owner's own 2nd-person
            // space re-opens for their 3rd-or-later person.
            let a130_allows = self.a130_shared_space(self.public.active_player) == Some(s);
            // C150 オウムブリーダー: the right neighbor's last-used space
            // re-opens for its owner on paying 1 grain.
            let c150_allows = self.c150_shared_space(self.public.active_player) == Some(s);
            if (self.public.used.contains(&s)
                && !bassinet_allows
                && !sleeping_corner_allows
                && !c129_allows
                && !little_peasant_allows
                && !occ_ignore_allows
                && !d024_allows
                && !a130_allows
                && !c150_allows)
                || s.additional_for(players) && group_occupied(&self.public.used, players)
            {
                return false;
            }
            match s {
                Space::Farmland => available_field(me),
                Space::FarmExpansion => {
                    can_build(me)
                        || affordable_room_bundle(me, 0, Some(self.public.round)).is_some()
                }
                Space::Fencing => {
                    any_placement_payer(&self.card_set.definitions, me, &self.public, s, can_fence)
                }
                Space::GrainUtilization => {
                    round_space_payers(s).iter().any(|payer| {
                        can_sow(payer)
                            || can_bake_registered(&self.card_set, payer)
                            || (me.played_cards.iter().any(|id| id == "B026") && can_fence(payer))
                    }) || self.can_unlock_bake_before_work(self.public.active_player)
                }
                Space::MajorImprovement => round_space_payers(s).iter().any(|payer| {
                    can_buy(
                        &self.card_set.definitions,
                        payer,
                        &self.public.improvement_market,
                    ) || crate::cards::per_card_generated::e123::can_buy_major_with_stack(
                        &self.card_set.definitions,
                        payer,
                        &self.public,
                    ) || minor_affordable(payer)
                }),
                Space::Lessons => own_cards.iter().any(|c| {
                    c.kind == crate::cards::CardKind::Occupation
                        && crate::cards::can_play_in_context(
                            &self.card_set,
                            c,
                            me,
                            play_context,
                            u32::from(occupations > 0),
                        )
                }),
                Space::ExtraLessons => {
                    let fee = if players == 3 || occupations >= 2 {
                        2
                    } else {
                        1
                    };
                    own_cards.iter().any(|c| {
                        c.kind == crate::cards::CardKind::Occupation
                            && crate::cards::can_play_in_context(
                                &self.card_set,
                                c,
                                me,
                                play_context,
                                fee,
                            )
                    })
                }
                Space::FamilyGrowthWithRoom => {
                    self.can_grow_on_room_space(me, Space::FamilyGrowthWithRoom)
                }
                Space::FamilyGrowthNoRoom => {
                    me.family < 5
                        && !crate::persistent_effects::is_action_prohibited(
                            me,
                            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
                        )
                }
                Space::ModestFamilyGrowth => {
                    self.public.round >= 5
                        && self.can_grow_on_room_space(me, Space::ModestFamilyGrowth)
                }
                Space::Cultivation => {
                    available_field(me) || round_space_payers(s).iter().any(|payer| can_sow(payer))
                }
                Space::HouseRedevelopment | Space::FarmRedevelopment => {
                    candidate_placement_payers(&self.card_set.definitions, me, &self.public, s)
                        .iter()
                        .any(|payer| {
                            let boosted = hammer_crusher_boosted(payer);
                            can_renovate(payer)
                                || action_renovation_payment(payer, None, Some(&self.card_set))
                                    .is_some()
                                || can_renovate(boosted.as_ref())
                                || action_renovation_payment(
                                    boosted.as_ref(),
                                    None,
                                    Some(&self.card_set),
                                )
                                .is_some()
                        })
                }
                _ => true,
            }
        });
        list
    }

    /// A025 Bassinet: the single space this player may enter this round —
    /// the first non-accumulating space used CHRONOLOGICALLY in the work
    /// phase (recorded in [`PublicState::first_non_accum_space_used`]), while
    /// it is occupied by exactly one person. Returns `None` when the player
    /// has no Bassinet, already used the ability this round, no
    /// non-accumulating space has been used yet, or that space no longer
    /// holds exactly one person (a later-used space can never qualify: only
    /// the first one is covered).
    fn bassinet_first_shared_space(&self, player: usize) -> Option<Space> {
        let me = &self.public.players[player];
        let has_bassinet = me.played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::BassinetFirstOccupied
                        }
                    )
                })
            })
        });
        if !has_bassinet || me.bassinet_first_occupied_used {
            return None;
        }
        let first = self.public.first_non_accum_space_used?;
        // Virtual action spaces (shared card-hosted spaces and the owner-only
        // D023 Pioneering Spirit) are never share targets: their printed
        // access stays owner-gated even when one other player occupies them.
        if first.is_virtual_action_space() {
            return None;
        }
        if first == Space::ForestClayGap
            && (!crate::card_action_space_ops::a162_sources_occupied(&self.public)
                || !crate::card_action_space_ops::a162_gap_history_is_valid(&self.public))
        {
            return None;
        }
        // Defensive: the recorder only stores non-accumulating spaces, but a
        // hand-built state (or an old save migrated by `serde(default)`) must
        // never turn an accumulating space into a share target.
        if first.accumulation_for(self.config.players).is_some() {
            return None;
        }
        // The occupant must be ANOTHER player: the Bassinet covers a space
        // "occupied by exactly one other player"; the owner's own first
        // placement can never qualify (official text: 他のプレイヤーが1人で
        // 使っている場合).
        if self
            .public
            .space_occupant_owner
            .get(&first)
            .copied()
            .is_some_and(|owner| owner == player)
        {
            return None;
        }
        let occupied = self
            .public
            .space_occupants
            .get(&first)
            .copied()
            .unwrap_or(0);
        (occupied == 1).then_some(first)
    }

    fn engine_card_prereqs_met(&self, card: &crate::cards::CardDefinition, player: usize) -> bool {
        for effect in &card.effects {
            match effect {
                crate::cards::CardEffect::Prerequisite {
                    rule: crate::cards::CardRequirement::WorkerOnSpace(space),
                } => {
                    if !crate::pass_left_special_ops::has_worker_on_space(
                        &self.public.used_by_player,
                        player,
                        *space,
                    ) {
                        return false;
                    }
                }
                crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations {
                    count,
                } if crate::pass_left_special_ops::distinct_building_resource_types(
                    &self.public.accumulations,
                    self.public.players.len(),
                ) < usize::from(*count) =>
                {
                    return false;
                }
                _ => {}
            }
        }
        true
    }

    pub(crate) fn check_night_loot_prereqs(&self, card_id: &str) -> Result<()> {
        use crate::cards::CardEffect;
        let Some(card) = self.card_set.definition(card_id) else {
            return Ok(());
        };
        let player_count = self.public.players.len();
        for effect in &card.effects {
            if let CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count } =
                effect
            {
                if crate::pass_left_special_ops::distinct_building_resource_types(
                    &self.public.accumulations,
                    player_count,
                ) < usize::from(*count)
                {
                    return Err(
                        "insufficient distinct building resource types on accumulation spaces"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }

    pub(crate) fn apply_night_loot_effects(
        &mut self,
        player: usize,
        card_id: &str,
        play_space: Option<Space>,
    ) -> Result<()> {
        use crate::cards::CardEffect;
        let counts: Vec<u8> = self
            .card_set
            .definition(card_id)
            .map(|card| {
                card.effects
                    .iter()
                    .filter_map(|effect| match effect {
                        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations {
                            count,
                        } => Some(*count),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        for count in counts {
            if self.card_set.definition(card_id).is_some_and(|card| {
                crate::on_play_real_actions::can_defer_e005(
                    card,
                    &self.public.accumulations,
                    self.public.players.len(),
                    play_space,
                )
            }) {
                // Ordinary worker play pauses in the post-work scan so the
                // owner chooses the two resource types.
                continue;
            }
            // E005 夜の戦利品: `dispatch_play_with_accumulations_and_space`
            // receives board accumulations read-only
            // (`DispatchContext.accumulations == None`), so execute it
            // here where `self.public.accumulations` is mutable.
            let player_count = self.public.players.len();
            let taken = crate::pass_left_special_ops::apply_e005_night_loot_auto(
                &mut self.public.players[player],
                &mut self.public.accumulations,
                player_count,
                usize::from(count),
            )?;
            for (space, _) in taken {
                if self.public.accumulations.get(&space) == Some(&0) {
                    self.public.accumulations.remove(&space);
                }
            }
        }
        Ok(())
    }

    pub(super) fn apply_post_play_engine_effects(
        &mut self,
        player: usize,
        card_id: &str,
        play_space: Option<Space>,
    ) -> Result<()> {
        let Some(card) = self.card_set.definition(card_id).cloned() else {
            return Ok(());
        };
        for effect in &card.effects {
            if let crate::cards::CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::WorkerOnSpace(space),
            } = effect
            {
                if !crate::pass_left_special_ops::has_worker_on_space(
                    &self.public.used_by_player,
                    player,
                    *space,
                ) {
                    return Err("worker must be on required action space".into());
                }
            }
        }
        for effect in &card.effects {
            if let crate::cards::CardEffect::OnPlayReturnWorkerFromSpace { space } = effect {
                // Returning a person must also release the occupancy count,
                // first-owner index and active placement record, not just
                // the used-space sets and the player's worker counter.
                crate::worker_relocation::retrieve_worker_mid_round(
                    &mut self.public,
                    player,
                    *space,
                    crate::worker_relocation::ReturnHomeSpacePolicy::VacateSpace,
                )?;
            }
        }
        self.apply_night_loot_effects(player, card_id, play_space)?;

        if card_id == "B022" {
            self.grant_b022_extra_person(player);
        }

        // C022 籠椅子 (Basket Chair): offer the optional move of the first
        // person placed this work phase onto this card. The current
        // placement has not committed yet, so a first record already
        // present is the target (Case A); when none exists the playing
        // person will become the first on commit and the resolution arms
        // a marker consumed by `commit_worker_placement` (Case B). A
        // first person on MeetingPlace is never offered (BGA restriction,
        // recorded in data/bga-card-specs/C022.json). The offer pauses
        // through the post-work chain like every other play pending.
        if self.pending.is_none()
            && self.public.active_player == player
            && self.public.workers_placed.get(player).copied().unwrap_or(0)
                < self.public.work_quota.get(player).copied().unwrap_or(0)
            && card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    crate::cards::CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn
                )
            })
        {
            let first = self
                .public
                .round_placement_history
                .records
                .iter()
                .find(|record| record.player == player && record.player_ordinal == 1);
            let offer_from_space: Option<Option<Space>> = match first {
                Some(record)
                    if record.status == crate::worker_relocation::PlacementStatus::Active =>
                {
                    record
                        .occupied_spaces()
                        .first()
                        .copied()
                        .filter(|space| *space != Space::MeetingPlace)
                        .map(Some)
                }
                Some(_) => None,
                None if play_space == Some(Space::MeetingPlace) => None,
                None => Some(None),
            };
            if let Some(from_space) = offer_from_space {
                self.pending = Some(crate::pending::PendingDecision::new(
                    0,
                    player,
                    crate::pending::PendingKind::Custom {
                        source_card: "C022".to_owned(),
                        payload: serde_json::json!({
                            "type": "c022_move_first_person",
                            "card": "C022",
                            "from_space": from_space,
                        }),
                    },
                    String::new(),
                    serde_json::json!({"phase": "After", "card_index": 0, "effect_index": 0}),
                ));
            }
        }

        // C003 馬車旅行 (Carriage Trip): offer the optional immediate extra
        // placement when played during the work phase and the owner still
        // has an unplaced person after the current placement. The current
        // placement has not committed yet, so `workers_placed` is one short;
        // requiring a strict gap below the quota means one person remains
        // after the commit. The offer pauses through the post-work chain,
        // and confirming grants the extra turn via
        // `immediate_extra_worker_player`.
        if self.pending.is_none()
            && self.public.active_player == player
            && self.public.work_quota.get(player).copied().unwrap_or(0)
                > self
                    .public
                    .workers_placed
                    .get(player)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(1)
            && card
                .effects
                .iter()
                .any(|effect| matches!(effect, crate::cards::CardEffect::OnPlayCarriageTrip))
        {
            self.pending = Some(crate::pending::PendingDecision::new(
                0,
                player,
                crate::pending::PendingKind::Custom {
                    source_card: "C003".to_owned(),
                    payload: serde_json::json!({
                        "type": "c003_extra_placement",
                        "card": "C003",
                    }),
                },
                String::new(),
                serde_json::json!({"phase": "After", "card_index": 0, "effect_index": 0}),
            ));
        }

        // Register card-provided action spaces (A039, A162, D116, E161).
        self.register_card_action_spaces(player, card_id);

        Ok(())
    }

    /// Registers card action spaces for cards that provide them. New cards
    /// declare the shared payload in `CardEffect::CardActionSpace`; the match
    /// remains for older band definitions and experimental sets.
    fn register_card_action_spaces(&mut self, player: usize, card_id: &str) {
        let mut declared = false;
        if let Some(card) = self.card_set.definition(card_id).cloned() {
            for effect in card.effects {
                if let crate::cards::CardEffect::CardActionSpace {
                    space,
                    access,
                    availability,
                    non_owner_toll,
                    effect,
                } = effect
                {
                    declared = true;
                    self.public.card_action_spaces.register_card_space(
                        card_id,
                        player,
                        space,
                        access,
                        availability,
                        non_owner_toll,
                        effect,
                    );
                }
            }
        }
        if declared {
            return;
        }
        match card_id {
            "A039" => self.public.card_action_spaces.register_a039_chapel(player),
            "A162" => self
                .public
                .card_action_spaces
                .register_a162_forest_tallyman(player),
            "D116" => self
                .public
                .card_action_spaces
                .register_d116_tree_inspector(player),
            "E161" => self
                .public
                .card_action_spaces
                .register_e161_elder_baker(player),
            _ => {}
        }
    }

    /// Whether `player` holds a played card granting `rule` (A025 Bassinet).
    fn player_has_passive(&self, player: usize, rule: crate::cards::PassiveRule) -> bool {
        self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive { rule: r } if *r == rule
                    )
                })
            })
        })
    }

    /// D050 対外援助 (Foreign Aid): whether `player`'s played D050-style
    /// passive forbids `space` because the space's round card was revealed
    /// in a forbidden round (12-14). `revealed` gains one card per round
    /// starting at round 1, so its index + 1 is the reveal round; base
    /// spaces and card-provided spaces never appear there and stay usable.
    /// E155 Visionary: true when `player` owns a played
    /// `BlockedFamilyGrowthUntilRound11` passive, the current round is at
    /// or before its `until_round`, and not every other player has grown
    /// their family yet (family > 2). From round 11 onward the owner may
    /// always grow; before that, the escape is all others having grown.
    pub(crate) fn e155_family_growth_blocked(&self, player: usize) -> bool {
        crate::cards::per_card_generated::e155::family_growth_blocked(
            &self.card_set,
            &self.public,
            player,
        )
    }

    fn round_action_space_forbidden(&self, player: usize, space: Space) -> bool {
        let Some(index) = self
            .public
            .revealed
            .iter()
            .position(|card| Space::from(*card) == space)
        else {
            return false;
        };
        let Ok(reveal_round) = u8::try_from(index + 1) else {
            return false;
        };
        self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::ForbidActionSpacesRevealedInRounds(
                                filter,
                            ),
                        } if filter.matches(reveal_round)
                    )
                })
            })
        })
    }

    /// A025 Bassinet bookkeeping shared by EVERY worker-placement commit site
    /// (`apply_with_plans_impl`, `preview_harvest`, `resume_post_work`): if
    /// this placement enters an already-used space through the Bassinet
    /// exception, consume the once-per-round ability. Must run BEFORE
    // [`Self::commit_worker_placement`] increments the occupant count — the
    /// exception requires exactly one occupant BEFORE the sharer arrives.
    pub(crate) fn consume_bassinet_share(&mut self, player: usize, space: Space) {
        if self.public.players[player].bassinet_first_occupied_used {
            return;
        }
        if !self.player_has_passive(player, crate::cards::PassiveRule::BassinetFirstOccupied) {
            return;
        }
        let occupied = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0);
        if occupied != 1 || space.accumulation_for(self.config.players).is_some() {
            return;
        }
        if Some(space) != self.bassinet_first_shared_space(player) {
            return;
        }
        self.public.players[player].bassinet_first_occupied_used = true;
    }

    /// C150 Parrot Breeder: the space the player to the right just used,
    /// reusable on the owner's turn for 1 grain. Empty accumulation spaces
    /// and the Meeting Place are excluded; a right neighbor with no
    /// placement this round yields no target.
    pub(crate) fn c150_shared_space(&self, player: usize) -> Option<Space> {
        let n = self.config.players;
        if n < 2 || player >= n {
            return None;
        }
        if self.public.players[player].supply.grain < 1 {
            return None;
        }
        if !self.player_has_passive(
            player,
            crate::cards::PassiveRule::ReuseRightNeighborLastSpace,
        ) {
            return None;
        }
        let right = crate::post_play_destination::right_neighbor_seat(player, n)?;
        if right != (player + n - 1) % n {
            return None;
        }
        let space = self
            .public
            .round_placement_history
            .previous_turn_player_last_space(player, n)?;
        if space == Space::MeetingPlace || !self.public.used.contains(&space) {
            return None;
        }
        if space.is_accumulation_space(n, self.card_set.enabled()) {
            let empty = if matches!(
                space,
                Space::SheepMarket | Space::PigMarket | Space::CattleMarket
            ) {
                self.public
                    .animal_accumulations
                    .get(&space)
                    .copied()
                    .unwrap_or(0)
                    == 0
            } else {
                self.public.accumulations.get(&space).copied().unwrap_or(0) == 0
            };
            if empty {
                return None;
            }
        }
        Some(space)
    }

    /// C150: pay 1 grain when entering the right neighbor's just-used space.
    /// Must run BEFORE commit_worker_placement.
    pub(crate) fn consume_c150_share(&mut self, player: usize, space: Space) {
        if self.c150_shared_space(player) == Some(space) {
            let _ = self.public.players[player]
                .supply
                .pay(crate::model::Good::Grain, 1);
        }
    }

    /// A130 ママっ子 (Mummy's Boy): once per round, while placing the owner's
    /// 3rd-or-later person, the space occupied by the owner's own 2nd person
    /// of the round may be used again. Derived from the per-round placement
    /// history instead of a Player flag: the 2nd placement space is the
    /// target, and a later record on the same space means the once-per-round
    /// reuse is already spent. The Meeting Place stays excluded (one person
    /// per round), matching the C150 reading of the shared-space gate.
    pub(crate) fn a130_shared_space(&self, player: usize) -> Option<Space> {
        if !self.player_has_passive(
            player,
            crate::cards::PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound,
        ) {
            return None;
        }
        if self.public.workers_placed.get(player).copied().unwrap_or(0) < 2 {
            return None;
        }
        let history = &self.public.round_placement_history;
        let space = history.player_nth_space(player, 2)?;
        if space == Space::MeetingPlace || space.is_virtual_action_space() {
            return None;
        }
        if !history.has_active_worker_on(player, space) {
            return None;
        }
        let already_reused = history
            .player_records(player)
            .any(|record| record.player_ordinal >= 3 && record.space == space);
        if already_reused {
            return None;
        }
        Some(space)
    }

    fn field_doctor_growth_available(&self, p: &Player) -> bool {
        !self.public.card_uses_game.contains_key("E092") && field_doctor_allows(p)
    }

    /// E151 (Delivery Nurse) is a live exception on a Wish for Children
    /// placement, rather than an on-play effect.  The ruling deliberately
    /// limits it to the no-room case: taking an ordinary room-requiring Wish
    /// space does not spend the once-per-game opportunity.  Urgent Wish
    /// already permits growth without a room, so its ordinary growth likewise
    /// does not spend E151.
    fn delivery_nurse_growth_available(&self, p: &Player, space: Space) -> bool {
        if self.public.card_uses_game.contains_key("E151")
            || !matches!(
                space,
                Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth | Space::FamilyGrowthNoRoom
            )
            || (space == Space::ModestFamilyGrowth && self.public.round < 5)
            || !delivery_nurse_allows(p)
        {
            return false;
        }

        let ordinary_growth_available = match space {
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                self.can_grow_family_with_room(p)
            }
            Space::FamilyGrowthNoRoom => {
                p.family < 5
                    && !crate::persistent_effects::is_action_prohibited(
                        p,
                        crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
                    )
            }
            _ => return false,
        };
        if ordinary_growth_available {
            return false;
        }

        // Use the same effective capacity as the ordinary growth gate.  A
        // card-granted extra bed must prevent E151 from being spent.
        self.effective_housing_capacity_for(p) <= usize::from(p.family)
    }

    fn can_grow_on_room_space(&self, p: &Player, space: Space) -> bool {
        if space == Space::ModestFamilyGrowth && self.public.round < 5 {
            return false;
        }
        if self.e155_family_growth_blocked(p.id) {
            return false;
        }
        self.can_grow_family_with_room(p)
            || self.field_doctor_growth_available(p)
            || self.delivery_nurse_growth_available(p, space)
    }

    // Regular, resumed and preview placements all operate on a speculative copy.
    pub(crate) fn execute_growth_checked_worker(
        &mut self,
        before: &Player,
        action: &Action,
    ) -> Result<()> {
        let a144_before = crate::a144_milestone::snapshot(self);
        if self.e155_family_growth_blocked(before.id)
            && matches!(
                action.space,
                Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom | Space::ModestFamilyGrowth
            )
        {
            return Err("family growth not permitted".into());
        }
        if matches!(
            action.space,
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth
        ) {
            let p = &self.public.players[before.id];
            if !self.can_grow_family_with_room(p) {
                if self.field_doctor_growth_available(p) {
                    // Preserve E092's existing priority and consumption
                    // behavior when both once-per-game cards are present.
                    self.public.card_uses_game.insert("E092".into(), 1);
                } else if self.delivery_nurse_growth_available(p, action.space) {
                    self.public.card_uses_game.insert("E151".into(), 1);
                    self.execute_worker_with_field_gains_with_delivery_nurse(before, action)?;
                    crate::a144_milestone::settle(self, &a144_before);
                    return Ok(());
                } else if !self.can_grow_on_room_space(p, action.space) {
                    return Err("family growth not permitted".into());
                }
            }
        }
        self.execute_worker_with_field_gains(before, action)?;
        crate::a144_milestone::settle(self, &a144_before);
        Ok(())
    }

    // A097 Freshman: the owner accepted replacing this Bake Bread action
    // with a free occupation play (already resolved inside the pending
    // resolver). Execute only the non-bake portion of the action so the
    // placement income and commit path run exactly once without baking.
    // A bake-only action has no non-bake portion; granting placement
    // income completes the action. Return the action actually executed so
    // later hooks and suspended continuations see the same non-bake detail.
    fn execute_a097_cancelled_worker(
        &mut self,
        before: &Player,
        action: &Action,
    ) -> Result<Action> {
        let player = before.id;
        let before = self.public.players[player].clone();
        let stripped = Action {
            space: action.space,
            detail: a097_replacement_detail(action).ok_or("unsupported A097 bake replacement")?,
        };
        let is_empty_sow = matches!(&stripped.detail, Detail::None)
            || matches!(&stripped.detail, Detail::Sow { plantings, bake } if plantings.is_empty() && *bake == 0)
            || matches!(&stripped.detail, Detail::SowDetailed { plantings, baking } if plantings.is_empty() && baking.is_empty())
            || matches!(&stripped.detail, Detail::AgrarianFences { pastures, plantings, baking, .. } if pastures.is_empty() && plantings.is_empty() && baking.is_empty());
        if is_bake_bread_detail(&action.detail)
            && is_empty_sow
            && matches!(action.space, Space::GrainUtilization)
        {
            use crate::field_sow_occ_ops::{settle_field_gains, FieldGainSource};
            crate::card_events::grant_placement_income(
                &self.card_set,
                &mut self.public,
                before.id,
                Some(action.space),
                &mut self.event_budget,
                &self.card_use_limits,
            )?;
            crate::card_events::settle_family_growth(self, before.id, before.family)?;
            let source = match action.space {
                Space::Farmland | Space::Cultivation => FieldGainSource::PlowAction,
                _ => FieldGainSource::CardPlow,
            };
            settle_field_gains(self, &before, source, &[])?;
            return Ok(stripped);
        }
        self.execute_worker_with_field_gains(&before, &stripped)?;
        Ok(stripped)
    }

    /// A094 怠惰な種まき (Lazy Sowman) follow-up placement stage for `player`.
    pub(crate) fn a094_stage(&self, player: usize) -> u8 {
        self.public.a094_stage(player)
    }

    /// Store the A094 stage for `player`, dropping trailing idle entries so the
    /// sparse `PublicState` field stays empty while the card is inactive.
    pub(crate) fn set_a094_stage(&mut self, player: usize, stage: u8) {
        if self.public.a094_followup_stage.len() <= player {
            if stage == A094_STAGE_IDLE {
                return;
            }
            self.public
                .a094_followup_stage
                .resize(player + 1, A094_STAGE_IDLE);
        }
        self.public.a094_followup_stage[player] = stage;
        while self.public.a094_followup_stage.last().copied() == Some(A094_STAGE_IDLE) {
            self.public.a094_followup_stage.pop();
        }
    }

    /// Record that `player` declined an unconditional Sow action on their own
    /// turn (A094 怠惰な種まき). The caller has already established which
    /// decline happened:
    ///
    /// * a board Sow from 「穀物活用」/「耕作」 that the owner did not take
    ///   (only baking / only plowing). BoardGameGeek thread 3481489 (designer
    ///   `ssmooth` + publisher `Ponton`, 2025-03-19/20) confirms that using
    ///   "Sow and/or bake bread" for baking alone counts as declining the
    ///   Sow, and the unofficial Compendium adds that the space itself must
    ///   still do something; and
    /// * a card-granted Sow the owner declined. The same thread records that
    ///   an unusable granted Sow is an accepted decline; only unconditional
    ///   grants qualify (official 2016 Lookout Appendix p.5: an unconditional
    ///   Sow does not cap the number of fields, the goods per field or the
    ///   crop type).
    ///
    /// A turn owes at most one follow-up placement: while the stage is no
    /// longer `IDLE` a second decline records nothing, which keeps decline
    /// chaining out of the state machine. BoardGameGeek thread 2108049 leaves
    /// that question open, so the engine does not chain. One person is
    /// performing this turn's action and is not committed yet, so two unplaced
    /// persons are required.
    pub(crate) fn note_a094_declined_sow(&mut self, player: usize) {
        if player != self.public.active_player {
            return;
        }
        if self.a094_stage(player) == A094_STAGE_DECLINED {
            return;
        }
        let owns_card = self
            .public
            .players
            .get(player)
            .is_some_and(|owner| owner.played_cards.iter().any(|id| id == "A094"));
        if !owns_card {
            return;
        }
        // One person performs this turn's action and is not committed yet, so
        // the follow-up placement needs a second unplaced person.
        let quota = self.public.work_quota[player];
        let placed = self.public.workers_placed[player];
        if quota.saturating_sub(placed) < 2 {
            return;
        }
        self.set_a094_stage(player, A094_STAGE_DECLINED);
    }

    /// A094: true while the owner's follow-up placement turn is open, i.e. the
    /// next placement of the round may enter any action space, even one another
    /// person already occupies. The official errata that no effect may reuse an
    /// occupied Meeting Place keeps that one space shut.
    pub(crate) fn a094_followup_placement_open(&self, player: usize) -> bool {
        self.a094_stage(player) == A094_STAGE_PLACING
    }

    /// A094 怠惰な種まき: record the follow-up placement owed when the owner used
    /// a board space that prints an unconditional Sow and sowed nothing —
    /// 「穀物活用」 for baking only, or 「耕作」 for plowing only. The unused
    /// plantings list is exactly the printed Sow the owner chose not to take.
    pub(crate) fn note_a094_board_declined_sow(&mut self, player: usize, action: &Action) {
        // Cost-substitution wrappers only carry the payment plan; the Sow
        // itself is the inner detail, the same normalization `day_laborer_gain`
        // applies.
        let detail = match &action.detail {
            Detail::WithCostSubstitution { detail, .. }
            | Detail::WithConstructionPayment { detail, .. } => detail.as_ref(),
            detail => detail,
        };
        // Typed baking on 「穀物活用」 is the same bake-only decline of the
        // printed Sow as `Sow`/`SowDetailed` with empty plantings: the Web
        // editor offers this route whenever a registered oven is owned, and
        // the engine accepts it as a standalone bake without any sowing.
        if action.space == Space::GrainUtilization
            && matches!(detail, Detail::BakeWithSources { baking } if !baking.is_empty())
        {
            self.note_a094_declined_sow(player);
            return;
        }
        let plantings = match (action.space, detail) {
            (Space::GrainUtilization, Detail::Sow { plantings, .. })
            | (Space::GrainUtilization, Detail::SowDetailed { plantings, .. })
            | (Space::GrainUtilization, Detail::AgrarianFences { plantings, .. })
            | (Space::Cultivation, Detail::Cultivate { plantings, .. })
            | (Space::Cultivation, Detail::CultivateTwo { plantings, .. }) => plantings,
            _ => return,
        };
        // Both spaces print an unconstrained Sow (`sow_unconditional` in the
        // spec), so a use that sows nothing is a decline of it; the shared
        // rule helper owns that predicate.
        let declined = plantings.is_empty();
        if crate::worker_placement_t3_ops::a094_declined_unconstrained_sow(declined, true) {
            self.note_a094_declined_sow(player);
        }
    }

    /// Space/worker bookkeeping shared by every worker-placement commit site
    /// (`apply_with_plans_impl`, `preview_harvest`, `resume_post_work`) so the
    /// round's chronological first-non-accumulating-space record (A025), the
    /// occupant count (A025/A026) and the used set can never drift between
    /// paths.
    pub(crate) fn commit_worker_placement(&mut self, player: usize, space: Space) {
        // Virtual action spaces (shared card-hosted spaces and the owner-only
        // D023 Pioneering Spirit) never enter the A025 "first non-accumulating
        // space used" record or the B024 lasso first-placement record: their
        // printed access is not a shared/occupancy exception candidate.
        self.record_lasso_first(player, (!space.is_virtual_action_space()).then_some(space));
        self.record_d024_first(player);
        // A094 怠惰な種まき: the follow-up placement itself is done. A decline
        // recorded during that same turn (stage `DECLINED` again) survives, so
        // the engine keeps the seat for one more follow-up placement.
        if self.a094_stage(player) == A094_STAGE_PLACING {
            self.set_a094_stage(player, A094_STAGE_IDLE);
        }
        if self.public.first_non_accum_space_used.is_none()
            && !space.is_virtual_action_space()
            && space.accumulation_for(self.config.players).is_none()
        {
            self.public.first_non_accum_space_used = Some(space);
        }
        self.public.used.insert(space);
        if space == Space::FamilyGrowthNoRoom
            && self.public.workers_placed[player] == 0
            && !self.public.space_occupants.contains_key(&space)
            && self.card_set.definition("C129").is_some()
        {
            self.public.c129_urgent_wish_first_worker = Some(player);
        }
        if self.public.used_by_player.len() <= player {
            self.public
                .used_by_player
                .resize_with(player + 1, BTreeSet::new);
        }
        self.public.used_by_player[player].insert(space);
        // A161 checks whether THIS card owner, rather than any opponent, has
        // already used a same-good accumulation space in the current work
        // phase. Keep the history only while that effect is relevant so
        // cardless/other-card state hashes remain byte-identical. On the
        // placement where A161 is first played, seed the history from the
        // already-recorded first owners before adding this current space.
        let tracks_work_phase_spaces = self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
                    )
                })
            })
        });
        if tracks_work_phase_spaces {
            let prior_spaces = self
                .public
                .space_occupant_owner
                .iter()
                .filter_map(|(used_space, owner)| (*owner == player).then_some(*used_space))
                .collect::<Vec<_>>();
            let player_state = &mut self.public.players[player];
            player_state.work_phase_used_spaces.extend(prior_spaces);
            player_state.work_phase_used_spaces.insert(space);
        }
        // B029 料理教室 (Cookery Lesson): placing a worker on a 授業 (Lessons)
        // action space is the Lessons half of the printed same-turn pair; the
        // cooking half is recorded by the cooking-conversion sites. 「授業」
        // covers every Lessons space (Lessons + 3p ExtraLessons), matching the
        // C131 個人教師 reading in docs/rule-decisions.md.
        if matches!(space, Space::Lessons | Space::ExtraLessons) {
            crate::special_rule_cards_ops::cookery_lesson_note_lessons_use(
                &mut self.public.players[player],
            );
        }
        // First-occupant identity (A025/A026): the sharer must be a different
        // player, so record WHO placed first. Kept when later placements land
        // (`or_insert`), cleared with the counts at round start.
        self.public
            .space_occupant_owner
            .entry(space)
            .or_insert(player);
        *self.public.space_occupants.entry(space).or_default() += 1;
        self.public.workers_placed[player] += 1;
        self.public
            .round_placement_history
            .record_placement(player, space);
        self.public.space_occupancy_ledger.record_validated_worker(
            space,
            player,
            crate::worker_placement_ops::WorkerTokenKind::RegularFamily,
        );
        // C022 籠椅子 Case B: the confirmed offer armed a marker before
        // this commit; the just-committed worker is the first person
        // placed this work phase, so move them onto the card now (the
        // origin space is vacated) and grant the immediate extra turn.
        let c022_marker = crate::cards::per_card_generated::c022::after_commit_marker(player);
        if self.public.card_uses.remove(&c022_marker).is_some()
            && space != Space::MeetingPlace
            && crate::worker_relocation::retrieve_worker_mid_round(
                &mut self.public,
                player,
                space,
                crate::worker_relocation::ReturnHomeSpacePolicy::VacateSpace,
            )
            .is_ok()
            && crate::worker_relocation::place_worker_on_card(&mut self.public, player, "C022")
                .is_ok()
        {
            self.immediate_extra_worker_player = Some(player);
        }
    }

    /// Commit a legacy registry-only card action space placement.
    pub(crate) fn commit_card_action_space_placement(&mut self, player: usize, _card_id: &str) {
        self.record_lasso_first(player, None);
        self.record_d024_first(player);
        self.public.workers_placed[player] += 1;
        // Legacy card action spaces have their own occupancy tracking and do
        // not participate in RoundPlacementHistory.
    }

    /// Commit a typed card-hosted space through the ordinary worker path.
    /// Returns `false` for board spaces and legacy registry-only actions.
    pub(crate) fn commit_typed_card_action(
        &mut self,
        player: usize,
        action: &Action,
        previous_player: &Player,
    ) -> Result<bool> {
        let Some((space, card_id)) = self.typed_card_action(action)? else {
            return Ok(false);
        };
        self.public
            .card_action_spaces
            .mark_space_occupied(&card_id, player)
            .map_err(|error| format!("{error:?}"))?;
        self.commit_work_action(
            player,
            &Action {
                space,
                detail: Detail::None,
            },
        )?;
        self.record_work_phase_commit(player, space, previous_player);
        Ok(true)
    }

    pub(crate) fn occupancy_ignore_allowed(&self, player: usize, space: Space) -> bool {
        use crate::cards::PassiveRule;
        // Virtual action spaces (shared card-hosted spaces and the owner-only
        // D023 Pioneering Spirit) are not occupancy-exception targets either:
        // their printed access is defined by the card, not by this rule set.
        if space == Space::ForestClayGap || space.is_virtual_action_space() {
            return false;
        }
        // A094 怠惰な種まき (Lazy Sowman): the follow-up placement of a declined
        // unconditional Sow may enter ANY action space, even one that already
        // holds a person. The official errata ("no effect of any card can allow
        // an occupied Meeting Place to be used again") keeps that space closed;
        // every other space stays openable regardless of who occupies it.
        if self.a094_followup_placement_open(player) && space != Space::MeetingPlace {
            return true;
        }
        let ledger = &self.public.space_occupancy_ledger;
        let occupants = ledger.occupants_of(space);
        if occupants.is_empty() {
            return false;
        }
        let others_only = occupants.iter().all(|tok| tok.player != player);
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationLessons)
            && matches!(space, Space::Lessons | Space::ExtraLessons)
            && others_only
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationNeighborRound13)
            && self.public.revealed.get(12).copied().map(Space::from) == Some(space)
            && self.config.players >= 3
            && occupants.iter().all(|tok| {
                tok.player != player
                    && (tok.player == (player + 1) % self.config.players
                        || tok.player == (player + self.config.players - 1) % self.config.players)
            })
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationUrgentWishFirstPerson)
            && space == Space::FamilyGrowthNoRoom
            && occupants.iter().all(|tok| {
                tok.player != player
                    && self
                        .public
                        .round_placement_history
                        .player_nth_placement(tok.player, 1)
                        .is_some_and(|rec| rec.space == space)
                    && self
                        .public
                        .round_placement_history
                        .player_records(tok.player)
                        .filter(|rec| rec.space == space)
                        .count()
                        == 1
            })
        {
            return true;
        }
        if self.player_has_passive(player, PassiveRule::IgnoreOccupationWishForChildren)
            && crate::worker_placement_ops::e021_can_ignore_occupation(ledger, player, space)
        {
            return true;
        }
        if self.player_has_passive(
            player,
            PassiveRule::IgnoreOccupationDayLaborerNonAccumulatingR1To9,
        ) && (1..=9).contains(&self.public.round)
            && space.accumulation_for(self.config.players).is_none()
            && ledger
                .occupants_of(Space::DayLaborer)
                .iter()
                .any(|tok| tok.player == player)
            && others_only
        {
            return true;
        }
        if self.player_has_passive(
            player,
            PassiveRule::IgnoreOccupationStoneAndBuildingResource,
        ) && crate::worker_placement_ops::e150_can_ignore_occupation(ledger, player, space)
        {
            return true;
        }
        false
    }

    /// Record returning-home round ledger facts for a committed work-phase action:
    /// worker placement origin, any newborns born on `space`, positive work-phase
    /// supply gains, and the play round for newly played cards (Issues #633 & #685).
    pub(crate) fn record_work_phase_commit(
        &mut self,
        player: usize,
        space: Space,
        previous_player: &Player,
    ) {
        let ordinal = self.public.workers_placed[player];
        let players = self.config.players;
        let card_mode = self.card_set.enabled();
        self.public
            .returning_home
            .record_worker_placement(player, space, ordinal, players, card_mode);
        // B140 農場労働者: count goods this worker action newly placed on the
        // farmyard (crops sown + animals added from supply). Diffing the
        // pre-action snapshot keeps animal moves (totals unchanged) out, and
        // this site runs only for worker-action commits, so harvest-time and
        // round-event placements are never counted.
        {
            let (crops_before, animals_before) = previous_player.farmyard_goods_count();
            let (crops_after, animals_after) = self.public.players[player].farmyard_goods_count();
            let placed = crops_after.saturating_sub(crops_before)
                + animals_after.saturating_sub(animals_before);
            let owner = &mut self.public.players[player];
            owner.work_phase_farmyard_goods_placed = owner
                .work_phase_farmyard_goods_placed
                .saturating_add(placed);
        }
        let newborn_delta = self.public.players[player]
            .newborns
            .saturating_sub(previous_player.newborns);
        // placement.newborn@1: attribute the newborns this placement's action
        // created to the just-committed placement through the single update
        // funnel (this is the commit path for every worker-placement commit
        // site; the late-birth resume path in `crate::model::pending_resume`
        // is the funnel's other entry).
        self.public
            .returning_home
            .attribute_newborns_to_placement(player, space, newborn_delta);
        let after_player = self.public.players[player].clone();
        self.public
            .returning_home
            .record_supply_delta(player, previous_player, &after_player);
        let round = self.public.round;
        let p = &mut self.public.players[player];
        for card_id in &p.played_cards {
            p.card_play_rounds.entry(card_id.clone()).or_insert(round);
        }
    }

    /// The common boundary for committed work and feeding/breeding projections.
    /// WorkPhaseEnd stays before returning home; the existing round-end
    /// dispatcher remains after the harvest.
    pub(crate) fn prepare_pre_harvest(&mut self) -> Result<()> {
        use crate::returning_home::ReturningHomeStage;
        if self.card_set.enabled()
            && !self
                .public
                .returning_home
                .is_stage_completed(ReturningHomeStage::ReturningHomeStart)
        {
            self.dispatch_work_phase_end()?;
        }
        self.run_pre_harvest_returning_home_stages()?;
        let _ = crate::worker_relocation::return_card_hosted_workers(&mut self.public);
        // B029 料理教室 (Cookery Lesson): every work turn of the round is over
        // before the harvest, so a Lessons flag from the last placement can
        // never combine with feeding-phase cooking or a round-end bake (the
        // printed trigger requires both uses 「同じ手番中に」).
        for p in &mut self.public.players {
            p.cookery_lesson_turn = crate::model::CookeryLessonTurnActivity::default();
            p.special_ops.c053_cooking_goods_this_turn = 0;
        }
        Ok(())
    }

    pub(crate) fn pause_at_night_school(&mut self) -> Result<Option<Transition>> {
        use crate::returning_home::ReturningHomeStage;
        if self.pending.is_some()
            || self.public.workers_placed != self.public.work_quota
            || self
                .public
                .returning_home
                .is_stage_completed(ReturningHomeStage::AfterReturningHome)
        {
            return Ok(None);
        }
        // A151/A152 are four-player cards; D018 蒸気鋤, the D097 無心する学生
        // harvest-start free occupation and the C092 秋の母 harvest-start
        // paid family growth are offered at every count.
        let four_player_offer = self.config.players == 4
            && (!crate::returning_home::copy_offers(self).is_empty()
                || (0..self.public.players.len())
                    .any(|owner| crate::returning_home::night_school_cost(self, owner).is_some()));
        let archway_offer = !crate::returning_home::archway_relocation_offers(self).is_empty()
            || !crate::returning_home::straw_hat_relocation_offers(self).is_empty();
        let carpenter = crate::cards::per_card_generated::d130::eligible_owner(self);
        let renovator = crate::cards::per_card_generated::e087::eligible_owner(self);
        let sowers = crate::e026_sundial::eligible_owners(self);
        if carpenter.is_none()
            && renovator.is_none()
            && sowers.is_empty()
            && !four_player_offer
            && !archway_offer
            && crate::returning_home::curator_effects(self).is_empty()
            && crate::returning_home::apiary_sow_effects(self).is_empty()
            && crate::returning_home::paid_farmland_effects(self).is_empty()
            && crate::returning_home::free_farmland_effects(self).is_empty()
            && crate::returning_home::harvest_start_free_occupation_effects(self).is_empty()
            && crate::returning_home::harvest_start_optional_family_growth_effects(self).is_empty()
            // C097 種子研究者: the seed-pair fee-0 occupation offer is open at
            // every player count, so it must reach the offer window too.
            && crate::returning_home::seed_pair_free_occupation_effects(self).is_empty()
        {
            return Ok(None);
        }
        if !self
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::ReturningHomeStart)
        {
            self.dispatch_work_phase_end()?;
            if let Some(mut offer) =
                crate::cards::per_card_generated::e087::first_end_offer(self, carpenter, renovator)
            {
                if !sowers.is_empty() {
                    offer.context["e026_queue"] = serde_json::json!(sowers);
                }
                self.pending = Some(offer.clone());
                return Ok(Some(Transition::Paused(Box::new(offer))));
            }
            if let Some(offer) = crate::e026_sundial::next_offer(self, sowers) {
                self.pending = Some(offer.clone());
                return Ok(Some(Transition::Paused(Box::new(offer))));
            }
        }
        self.run_returning_home_stages(true)?;
        Ok(self
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone()))))
    }

    pub(crate) fn open_night_school_harvest(&mut self) -> Result<Transition> {
        use crate::pending::{Continuation, PendingDecision, PendingKind};
        self.prepare_pre_harvest()?;
        if self
            .public
            .players
            .iter()
            .flat_map(|p| &p.played_cards)
            .any(|card| {
                matches!(card.as_str(), "C029" | "C098")
                    && crate::harvest::field_bonus_exchange_rule(&self.card_set, card).is_some()
            })
        {
            // Let the harvest engine collect and order all genuine field bonuses.
            // Its provisional feeding/breeding plans will not be executed.
            let mut trial = self.clone();
            trial.finish_night_school_round()?;
            if let Some(offer) = trial.pending.as_mut().filter(|pending| {
                crate::returning_home::night_school_field_bonus(pending).is_some()
            }) {
                offer.context["night_school_field_choices"] = serde_json::Value::Bool(true);
                let transition = Transition::Paused(Box::new(offer.clone()));
                *self = trial;
                return Ok(transition);
            }
        }
        let id = self.next_decision_id;
        self.next_decision_id = id.checked_add(1).ok_or("decision ID overflow")?;
        let context = serde_json::json!({"type":crate::returning_home::NIGHT_SCHOOL_HARVEST_TYPE});
        let pending = PendingDecision {
            id,
            player: 0,
            kind: PendingKind::Custom {
                source_card: "A152".into(),
                payload: context.clone(),
            },
            state_hash_before: self.state_hash(),
            context,
            continuation: Continuation::None,
        };
        self.pending = Some(pending.clone());
        Ok(Transition::Paused(Box::new(pending)))
    }

    /// CPU-owned C098 still precedes the human's feeding handoff.
    pub(crate) fn decline_night_school_cpu_field_choices(&mut self) -> Result<bool> {
        if !self.pending().is_some_and(|pending| {
            pending.player != 0
                && pending.context["night_school_field_choices"] == true
                && crate::returning_home::night_school_field_bonus(pending).is_some()
        }) {
            return Ok(false);
        }
        self.resolve_pending_and_resume(
            crate::pending::PendingResolution::HarvestBonusAndRefreshPlans {
                choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice::Decline,
            },
        )?;
        Ok(true)
    }

    /// A synchronous caller owns its policy; record the plans it chose so
    /// replay need not reconstruct that caller. Project the same decline and
    /// returning-home continuation, without resolving or advancing real work.
    fn plan_automatic_night_school_decline(
        &self,
        pending: &crate::pending::PendingDecision,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<crate::pending::PendingResolution> {
        let crate::pending::Continuation::ReturningHome(cont) = &pending.continuation else {
            return Err("Night-School Student is not in the returning-home phase".into());
        };
        let mut projected = self.search_clone();
        projected.pending = None;
        let payload = serde_json::json!({"action":"decline"});
        crate::returning_home::apply_returning_home_resolution(&mut projected, pending, &payload)?;
        if !matches!(
            crate::returning_home::resume_returning_home_continuation(
                &mut projected,
                (**cont).clone()
            )?,
            Transition::Completed
        ) {
            // Another owner decision follows; the last one carries the plans.
            return Ok(crate::returning_home::night_school_decline());
        }
        if (crate::returning_home::is_copy_offer(pending)
            || crate::returning_home::is_archway_offer(pending)
            || crate::returning_home::is_straw_hat_offer(pending))
            && projected.pause_at_night_school()?.is_some()
        {
            return Ok(crate::returning_home::night_school_decline());
        }
        projected.prepare_pre_harvest()?;
        let (feeding, breeding) = projected.night_school_harvest_plans(policy)?;
        Ok(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({
                "action":"decline",
                "feeding":feeding,
                "breeding":breeding,
            }),
        })
    }

    fn night_school_harvest_plans(
        &self,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<(Vec<FeedingPlan>, Vec<BreedingPlan>)> {
        let mut fields = self.search_clone();
        fields.harvest_fields()?;
        let feeding = (0..self.public.players.len())
            .map(|owner| policy.plan_feeding(&fields.observation(owner).expect("valid player")))
            .collect::<Vec<_>>();
        for plan in &feeding {
            plan.validate()?;
        }
        let mut fed = self.search_clone();
        fed.project_prepared_harvest_feeding(&feeding)?;
        let breeding = (0..self.public.players.len())
            .map(|owner| policy.plan_breeding(&fed.observation(owner).expect("valid player")))
            .collect::<Vec<_>>();
        Ok((feeding, breeding))
    }

    pub(crate) fn resume_after_work_phase_rooms(
        &mut self,
        manual: bool,
        remaining: Vec<String>,
        e026_queue: Vec<usize>,
    ) -> Result<()> {
        // Do not re-dispatch work-phase gains or reopen a consumed offer.
        if let Some(mut offer) =
            crate::cards::per_card_generated::e087::next_end_offer(self, remaining)
        {
            if !e026_queue.is_empty() {
                offer.context["e026_queue"] = serde_json::json!(e026_queue);
            }
            self.pending = Some(offer);
            return Ok(());
        }
        if let Some(offer) = crate::e026_sundial::next_offer(self, e026_queue) {
            self.pending = Some(offer);
            return Ok(());
        }
        self.run_returning_home_stages(true)?;
        if self.pending.is_none() {
            if manual && HARVEST_ROUNDS.contains(&self.public.round) {
                self.open_night_school_harvest()?;
            } else {
                self.finish_night_school_round()?;
            }
        }
        Ok(())
    }

    pub(crate) fn finish_night_school_round(&mut self) -> Result<()> {
        self.prepare_pre_harvest()?;
        if !HARVEST_ROUNDS.contains(&self.public.round) {
            return self.next_worker_or_round(None, None);
        }
        let (feeding, breeding) = self.night_school_harvest_plans(&SimpleHarvestDetails)?;
        self.next_worker_or_round(Some(&feeding), Some(&breeding))
    }

    /// Execute the ordered pre-harvest returning-home stages (`ReturningHomeStart` ->
    /// `WorkerReturning` + real worker-return boundary -> `DuringReturningHome` ->
    /// `AfterReturningHome`). Idempotent per round via `completed_stages`.
    ///
    /// A stage that pauses for a player decision makes this return `Err`: the
    /// current call sites (commit path, previews, harvest resume) cannot yet
    /// route a `Continuation::ReturningHome` pause back into the remaining
    /// pipeline, so failing loudly is safer than marking stages complete or
    /// skipping the harvest. Only mandatory gains are collected here today;
    /// optional cards need resume chaining before they can be collected.
    pub fn run_pre_harvest_returning_home_stages(&mut self) -> Result<()> {
        self.run_returning_home_stages(false)
    }

    fn run_returning_home_stages(&mut self, allow_offers: bool) -> Result<()> {
        use crate::returning_home::{execute_returning_home_queue, ReturningHomeStage};
        // C051 漁網: a round in which another player paid the Fishing toll
        // refills Fishing with 2 food from the general supply. The round-scoped
        // flag is consumed, so re-entering these stages cannot refill twice.
        if self.card_set.enabled() {
            crate::cards::per_card_generated::c051::return_home_refill(&mut self.public);
        }
        crate::cards::per_card_generated::d074::close_turn(&mut self.public);
        // The work phase is over: later gains no longer count for A053.
        self.public.count_work_phase_building_gains(false);
        let stages = [
            ReturningHomeStage::ReturningHomeStart,
            ReturningHomeStage::WorkerReturning,
            ReturningHomeStage::DuringReturningHome,
            ReturningHomeStage::AfterReturningHome,
        ];
        for stage in stages {
            if self.public.returning_home.is_stage_completed(stage) {
                continue;
            }
            let mut effects = crate::returning_home::scheduled_gains(self, stage);
            let four_players = self.config.players == 4;
            if allow_offers && four_players && stage == ReturningHomeStage::ReturningHomeStart {
                effects.extend(crate::returning_home::copy_offers(self));
            }
            // D051 Archway (Issue #3724): just before the returning-home
            // phase the person on Archway may move onto an unoccupied
            // action space. Offered at every player count.
            if allow_offers && stage == ReturningHomeStage::ReturningHomeStart {
                effects.extend(crate::returning_home::archway_relocation_offers(self));
                // E010 Straw Hat (Issue #3605): at the end of the work
                // phases of rounds 3 and 6 the person on Farmland may
                // move to an unoccupied space or gain 1 food.
                effects.extend(crate::returning_home::straw_hat_relocation_offers(self));
            }
            if allow_offers && stage == ReturningHomeStage::AfterReturningHome {
                if four_players {
                    effects.extend(crate::returning_home::night_school_effects(self));
                }
                effects.extend(crate::returning_home::curator_effects(self));
                effects.extend(crate::returning_home::apiary_sow_effects(self));
                effects.extend(crate::returning_home::paid_farmland_effects(self));
                effects.extend(crate::returning_home::free_farmland_effects(self));
                effects.extend(crate::returning_home::harvest_start_free_occupation_effects(self));
                effects.extend(
                    crate::returning_home::harvest_start_optional_family_growth_effects(self),
                );
                let seed_offers = crate::returning_home::seed_pair_free_occupation_effects(self);
                effects.extend(seed_offers);
            }
            let transition = execute_returning_home_queue(self, stage, effects)?;
            if let Transition::Paused(pending) = transition {
                if allow_offers
                    && (crate::returning_home::is_pre_harvest_offer(&pending)
                        || crate::returning_home::is_copy_offer(&pending)
                        || crate::returning_home::is_archway_offer(&pending)
                        || crate::returning_home::is_straw_hat_offer(&pending))
                {
                    return Ok(());
                }
                return Err(format!(
                    "returning-home stage {stage:?} paused for a decision; paused returning-home decisions are not yet wired into this path"
                ));
            }
            if stage == ReturningHomeStage::WorkerReturning {
                self.public.returning_home.workers_returned = true;
            }
        }
        Ok(())
    }

    /// Execute the post-harvest `RoundEnd` stage. Idempotent per round.
    ///
    /// Card-declared optional payments (A029 ビールベンチ,
    /// `CardEffect::ReturningHomeOptionalPayment`) schedule here through
    /// `returning_home::scheduled_round_end_effects` and pause with the
    /// owner's Accept/Decline decision (stored on `Game::pending` with a
    /// `Continuation::ReturningHome` at the `RoundEnd` stage). The returned
    /// `Transition::Paused` tells the round-flow callers
    /// (`next_worker_or_round`, `finish_harvest_resume`) to stop before the
    /// round-end dispatch; the resolution resumes the remaining queue and the
    /// round tail via [`Self::finish_round_end_after_pause`]. The one-shot
    /// headless path resolves the pause with the stored decline default, so
    /// `apply` never surfaces it.
    pub fn run_post_harvest_round_end_stage(&mut self) -> Result<Transition> {
        use crate::returning_home::{execute_returning_home_queue, ReturningHomeStage};
        if !self
            .public
            .returning_home
            .is_stage_completed(ReturningHomeStage::RoundEnd)
        {
            let effects = crate::returning_home::scheduled_round_end_effects(self);
            let transition =
                execute_returning_home_queue(self, ReturningHomeStage::RoundEnd, effects)?;
            if let Transition::Paused(pending) = transition {
                return Ok(Transition::Paused(pending));
            }
        }
        Ok(Transition::Completed)
    }

    /// The tail of `next_worker_or_round` after the `RoundEnd` stage completed:
    /// round-end card dispatch, the A165 猪飼い extra breeds, and the round
    /// advance. Shared with the returning-home pause resume
    /// (`Continuation::ReturningHome` at `ReturningHomeStage::RoundEnd`), so a
    /// paused optional payment (A029) and the uninterrupted round flow take
    /// exactly the same boundary.
    pub(crate) fn finish_round_end_after_pause(&mut self) -> Result<()> {
        // C084 ライ麦飼料 family (A084/C084/D167): the round has fully
        // resolved (workers placed, harvest done). The dispatch fires in
        // every round; each card's own condition (non-harvest rounds only)
        // gates whether anything happens.
        if self.card_set.enabled() {
            self.dispatch_round_end()?;
        }
        // A165 猪飼い (Pig Breeder): the round-12-end species-specific extra
        // breed resolves on this same boundary, after the ordinary round-end
        // dispatch and while the round counter still holds 12. An open pending
        // decision means the boundary has not finished resolving; the resumed
        // pass reruns it, and the rule's once-per-game flag keeps the breed to
        // exactly one offspring.
        if self.card_set.enabled() && self.pending.is_none() {
            self.resolve_round_end_extra_breeds_for_owners()?;
        }
        // A127 間借り人 (Lodger): temporary card housing (registered on play
        // through `PassiveRule::TemporaryHousing`) expires at the returning-home
        // phase of its deadline round (9). The shared resolver clamps the
        // owner's family down to the remaining housing when no other room
        // exists. A no-op for games without temporary housing rules, so
        // existing state hashes and replays stay byte-identical.
        self.resolve_temporary_housing_expiries(self.public.round);
        if self.public.round == 14 {
            self.public.finished = true;
        } else {
            self.start_round()?;
        }
        Ok(())
    }

    /// C125 夜間労働者 (Nightworker): accumulation spaces eligible for the
    /// owner's optional before-work-phase placement — free-to-enter
    /// accumulation spaces of a building material (wood/clay/reed/stone)
    /// whose count in the owner's personal supply is 0. Food accumulations
    /// are excluded (`card_effect_special_ops::is_building_material`), and
    /// the same revealed/unused/mutual-exclusion filter
    /// `available_spaces_for_resume` uses keeps unrevealed and occupied
    /// spaces out. Returns an empty list when the owner has no free worker
    /// left in this work phase.
    pub(crate) fn before_work_phase_worker_options(&self, owner: usize) -> Vec<Space> {
        if self.public.finished || self.pending.is_some() {
            return vec![];
        }
        let placed = self.public.workers_placed.get(owner).copied().unwrap_or(0);
        let quota = self.public.work_quota.get(owner).copied().unwrap_or(0);
        if placed >= quota {
            return vec![];
        }
        let players = self.config.players;
        self.available_spaces_for_resume()
            .into_iter()
            .filter(|&space| {
                let Some((good, _)) = space.accumulation_for(players) else {
                    return false;
                };
                crate::card_effect_special_ops::is_building_material(good)
                    && self.public.players[owner].supply.get(good) == 0
            })
            .collect()
    }

    /// C125 夜間労働者 (Nightworker): create the optional night-placement
    /// offer at the start of a work phase, for the first eligible owner in
    /// seat order. Does nothing when no owner qualifies (card not played,
    /// no free worker, or every building material already counted in the
    /// owner's personal supply) or when a decision is already stored.
    pub(crate) fn offer_before_work_phase_placement(&mut self) -> Result<()> {
        if self.public.finished || self.pending.is_some() || !self.card_set.enabled() {
            return Ok(());
        }
        for owner in 0..self.public.players.len() {
            if !self.player_has_passive(
                owner,
                crate::cards::PassiveRule::BeforeWorkPhaseWorkerPlacement,
            ) {
                continue;
            }
            let options = self.before_work_phase_worker_options(owner);
            if options.is_empty() {
                continue;
            }
            let decision_id = self.next_decision_id;
            self.next_decision_id += 1;
            self.pending = Some(crate::pending::PendingDecision::new(
                decision_id,
                owner,
                crate::pending::PendingKind::BeforeWorkPhaseWorkerPlacement {
                    source_card: "C125".to_string(),
                    options,
                },
                self.state_hash(),
                serde_json::json!({ "type": "before_work_phase_placement", "owner": owner }),
            ));
            return Ok(());
        }
        Ok(())
    }

    /// A076 わら粘土 (Cob): each work-phase start offers the owner the printed
    /// 1 grain -> 2 clay + 1 food exchange while they hold at least 1 clay and
    /// 1 grain. The generic work-phase-start dispatch has no resolution
    /// window, so the offer is raised here as its own pending decision.
    pub(crate) fn offer_work_phase_start_optional_exchange(&mut self) -> Result<()> {
        if self.public.finished || self.pending.is_some() || !self.card_set.enabled() {
            return Ok(());
        }
        let count = self.public.players.len();
        for offset in 0..count {
            let seat = (self.public.start_player + offset) % count;
            let played = self.public.players[seat].played_cards.clone();
            for card_id in played {
                if card_id != "A076" {
                    continue;
                }
                let Some(def) = self.card_set.definition(&card_id) else {
                    continue;
                };
                for effect in &def.effects {
                    let crate::cards::CardEffect::WorkPhaseStartOptionalExchange {
                        give,
                        give_amount,
                        receive,
                        require_good,
                        require_amount,
                    } = effect
                    else {
                        continue;
                    };
                    let supply = &self.public.players[seat].supply;
                    if supply.get(*require_good) < *require_amount
                        || supply.get(*give) < *give_amount
                    {
                        continue;
                    }
                    let decision_id = self.next_decision_id;
                    self.next_decision_id = self
                        .next_decision_id
                        .checked_add(1)
                        .ok_or("decision ID overflow")?;
                    let payload = serde_json::json!({
                        "type": "a076_work_phase_start_exchange",
                        "card": card_id,
                        "give": give,
                        "give_amount": give_amount,
                        "receive": receive,
                        "owner": seat,
                    });
                    let mut pending = crate::pending::PendingDecision::new(
                        decision_id,
                        seat,
                        crate::pending::PendingKind::Custom {
                            source_card: card_id.clone(),
                            payload: payload.clone(),
                        },
                        self.state_hash(),
                        payload,
                    );
                    pending.continuation = crate::pending::Continuation::RoundSpace;
                    self.pending = Some(pending);
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// C103 青果商 (Green Grocer): each work-phase start offers the owner
    /// exactly one of the six printed exchanges, or a decline. Options the
    /// owner cannot pay, or whose received animals have no legal home, are
    /// omitted from the offer.
    pub(crate) fn offer_work_phase_start_choose_exchange(&mut self) -> Result<()> {
        if self.public.finished || self.pending.is_some() || !self.card_set.enabled() {
            return Ok(());
        }
        let count = self.public.players.len();
        for offset in 0..count {
            let seat = (self.public.start_player + offset) % count;
            if !self.public.players[seat]
                .played_cards
                .iter()
                .any(|id| id == "C103")
            {
                continue;
            }
            let Some(def) = self.card_set.definition("C103") else {
                continue;
            };
            let mut available = Vec::new();
            for effect in &def.effects {
                let crate::cards::CardEffect::StartRoundChooseExchange { options } = effect else {
                    continue;
                };
                for (index, option) in options.iter().enumerate() {
                    let player = &self.public.players[seat];
                    if option
                        .give
                        .iter()
                        .any(|(good, amount)| player.supply.get(*good) < *amount)
                        || option
                            .give_animals
                            .iter()
                            .any(|(animal, amount)| player.animal_count(*animal) < *amount)
                    {
                        continue;
                    }
                    let mut trial = player.clone();
                    let mut legal = true;
                    for (good, amount) in &option.give {
                        if trial.supply.pay(*good, *amount).is_err() {
                            legal = false;
                            break;
                        }
                    }
                    if legal {
                        for (animal, amount) in &option.give_animals {
                            if crate::field_sow_occ_ops::remove_animals_from_any_location(
                                &mut trial, *animal, *amount,
                            )
                            .is_err()
                            {
                                legal = false;
                                break;
                            }
                        }
                    }
                    if legal {
                        for (animal, amount) in &option.receive_animals {
                            let plan =
                                crate::card_events::auto_animal_plan(&trial, *animal, *amount);
                            if plan.discard > 0
                                || place_animals(
                                    &mut trial,
                                    &plan,
                                    *amount,
                                    &self.card_set.definitions,
                                )
                                .is_err()
                            {
                                legal = false;
                                break;
                            }
                        }
                    }
                    if legal {
                        available.push(serde_json::json!({
                            "index": index,
                            "give": option.give,
                            "give_animals": option.give_animals,
                            "receive": option.receive,
                            "receive_animals": option.receive_animals,
                        }));
                    }
                }
            }
            if available.is_empty() {
                continue;
            }
            let decision_id = self.next_decision_id;
            self.next_decision_id = self
                .next_decision_id
                .checked_add(1)
                .ok_or("decision ID overflow")?;
            let payload = serde_json::json!({
                "type": "c103_round_start_exchange",
                "card": "C103",
                "owner": seat,
                "options": available,
            });
            let mut pending = crate::pending::PendingDecision::new(
                decision_id,
                seat,
                crate::pending::PendingKind::Custom {
                    source_card: "C103".into(),
                    payload: payload.clone(),
                },
                self.state_hash(),
                payload,
            );
            pending.continuation = crate::pending::Continuation::RoundSpace;
            self.pending = Some(pending);
            return Ok(());
        }
        Ok(())
    }

    /// C125 夜間労働者: apply an accepted night placement — move the space's
    /// whole accumulation into the owner's personal supply and place one
    /// person there against the normal worker quota. The printed text has
    /// the game continue from the start player afterwards, so
    /// `active_player` is deliberately left untouched. (Level-1 scope: the
    /// placement is a rules placement, not a regular worker action, so
    /// after-worker card triggers do not fire on it.)
    pub(crate) fn apply_before_work_phase_worker_placement(
        &mut self,
        owner: usize,
        space: Space,
    ) -> Result<()> {
        let Some((good, _)) = space.accumulation_for(self.config.players) else {
            return Err("night placement space is not an accumulation space".into());
        };
        crate::cards::per_card_generated::b138::collect_tax_before_taking(
            &self.card_set,
            &mut self.public,
            self.config.players,
            owner,
            space,
        )?;
        crate::cards::per_card_generated::c051::collect_toll_before_using(
            &self.card_set,
            &mut self.public,
            owner,
            space,
        )?;
        let n = self.public.accumulations.remove(&space).unwrap_or(0);
        self.public.players[owner].supply.gain(good, n);
        self.commit_worker_placement(owner, space);
        Ok(())
    }

    fn c129_can_share_urgent_wish(&self, player: usize) -> bool {
        let space = Space::FamilyGrowthNoRoom;
        // Occupancy must be exactly one person by BOTH occupancy records: the
        // legacy per-space count map and the shared SpaceOccupancyLedger
        // (issue #1597's common placement base). Real placements update the
        // two together in `commit_worker_placement`, so taking the larger
        // count is a no-op there; it only closes the gap for states where one
        // record carries a co-occupant the other has not replayed (for
        // example a second person of the round recorded only in the shared
        // ledger). Two or more occupants are not a single-occupant share.
        let occupants = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0)
            .max(
                u8::try_from(self.public.space_occupancy_ledger.occupants_of(space).len())
                    .unwrap_or(u8::MAX),
            );
        (12..=13).contains(&self.public.round)
            && occupants == 1
            && self
                .public
                .c129_urgent_wish_first_worker
                .is_some_and(|first| {
                    first != player && self.public.space_occupant_owner.get(&space) == Some(&first)
                })
            && self.player_has_passive(
                player,
                crate::cards::PassiveRule::SecondSpouseUrgentWishForChildren,
            )
    }

    /// Whether `player` may place on an already-used `space` via A025 Bassinet
    /// (first non-accumulating single-occupant space, once per round) or A026
    /// Sleeping Corner (the Wish-for-Children space with one occupant).
    /// Shared by `legal_spaces`, the apply gate and `preview_harvest` so every
    /// entry point agrees.
    pub(crate) fn passive_shared_space_allowed(&self, player: usize, space: Space) -> bool {
        // Virtual action spaces (shared card-hosted spaces and the owner-only
        // D023 Pioneering Spirit) are never shared: their printed access stays
        // owner-gated, so B151/A025-style re-entries stay out of every entry
        // point (`legal_spaces`, the apply gate and `preview_harvest`).
        if !self.lasso_allows(player, Some(space)) || space.is_virtual_action_space() {
            return false;
        }
        // D050 対外援助: sharing never reopens a forbidden round space.
        if self.round_action_space_forbidden(player, space) {
            return false;
        }
        if matches!(
            space,
            Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom | Space::ModestFamilyGrowth
        ) && self.e155_family_growth_blocked(player)
        {
            return false;
        }
        // B138 森の守護者: sharing/ignoring occupancy never bypasses the
        // mandatory pre-use food tax on a wood accumulation space with >= 5 wood.
        if !crate::cards::per_card_generated::b138::can_use_space(
            &self.card_set,
            &self.public,
            self.config.players,
            player,
            space,
        ) {
            return false;
        }
        // C051 漁網: sharing Fishing never bypasses the non-owner toll.
        if !crate::cards::per_card_generated::c051::can_use_space(
            &self.card_set,
            &self.public,
            player,
            space,
        ) {
            return false;
        }
        // A130 ママっ子: the owner's own 2nd-person space of this round,
        // reused once by their 3rd-or-later person. The occupant is the owner
        // themselves, so this must stay ahead of the self-share rejection
        // below; the shared common gates above still apply.
        if self.a130_shared_space(player) == Some(space) {
            return true;
        }
        if space == Space::ForestClayGap {
            return self.a162_bassinet_share_allowed(player);
        }
        // D024: the 4th person of a declared simultaneous pair may re-enter
        // the space the owner's own 3rd person was just placed on (the B024
        // livestock-market restriction above still applies when both cards
        // are held and B024 was declared for the same pair).
        if self.d024_second_placement_space(player) == Some(space) {
            return true;
        }
        // B151 小百姓 (Little Peasant): every action space EXCEPT the Meeting
        // Place counts as unoccupied for the owner while they live in a
        // 2-room wooden house — no exactly-one-occupant condition (unlike
        // A025/A026 below). The additional-space mutual-exclusion rule stays
        // engine-level data and is enforced separately by every caller, so
        // it is not part of this gate.
        if space != Space::MeetingPlace && self.little_peasant_active(player) {
            return true;
        }
        if self.occupancy_ignore_allowed(player, space) {
            return true;
        }
        let me = &self.public.players[player];
        let occupied = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0);
        if occupied != 1 {
            return false;
        }
        // The single occupant must be a DIFFERENT player: both official texts
        // cover a space "another player is using alone" (A025: 他のプレイヤー
        // が1人で使っている最初の累積でないアクションスペース, A026: 他のプレイ
        // ヤーの労働者がいる), and the base rule (2016 Lookout p.8) already
        // forbids using one space twice in a work phase. A re-entry by the
        // first occupant themselves is therefore never a share.
        if self.public.space_occupant_owner.get(&space).copied() == Some(player) {
            return false;
        }
        // A026 Sleeping Corner: either Wish-for-Children space (Basic or
        // Urgent) with exactly one occupant — the owner check above already
        // rejects a self-share (occupied_by_others: true).
        if me.has_sleeping_corner
            && matches!(
                space,
                Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom
            )
        {
            return true;
        }
        if space == Space::FamilyGrowthNoRoom && self.c129_can_share_urgent_wish(player) {
            return true;
        }
        if self.c150_shared_space(player) == Some(space) {
            return true;
        }
        self.player_has_passive(player, crate::cards::PassiveRule::BassinetFirstOccupied)
            && !me.bassinet_first_occupied_used
            && space.accumulation_for(self.config.players).is_none()
            && Some(space) == self.bassinet_first_shared_space(player)
    }

    /// A025 may enter the Forest Tallyman's first occupied, non-accumulating
    /// space. Ordinary occupancy-ignoring cards do not grant this access.
    pub(crate) fn a162_bassinet_share_allowed(&self, player: usize) -> bool {
        self.bassinet_first_shared_space(player) == Some(Space::ForestClayGap)
    }

    /// B151 小百姓 (Little Peasant): true when `player` owns the card and
    /// lives in a 2-room wooden house — the live condition of the printed
    /// occupancy rule. The Meeting Place exception is checked by the callers.
    fn little_peasant_active(&self, player: usize) -> bool {
        let me = &self.public.players[player];
        me.house == House::Wood
            && me.rooms() == 2
            && self.player_has_passive(
                player,
                crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace,
            )
    }

    /// Dispatch the after-sow trigger (`card_events::dispatch_after_sow_with_payload`)
    /// for the player who just resolved a Sow, recording the rich `SowPayload` on
    /// `Player::last_sow_payload`. Called by the engine's sow sites
    /// (GrainUtilization / Cultivation) right after `engine::sow` succeeded with
    /// at least one planting.
    pub(crate) fn dispatch_after_sow_with_payload(
        &mut self,
        player: usize,
        payload: crate::sow_hooks::SowPayload,
    ) -> Result<()> {
        crate::card_events::dispatch_after_sow_with_payload_and_pause(
            &self.card_set,
            player,
            Some(&payload),
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// Execute a granted-action pending resolution (e.g., E115 Seed Servant:
    /// `CardEffect::GrantActionAfterSpace`). `None` declines the optional
    /// granted action. The accepted `Detail` shapes mirror the ordinary
    /// Bake Bread / Sow spaces (`Detail::Sow` / `Detail::SowDetailed`), and
    /// execution goes through the same canonical baking / sow helpers, so a
    /// granted action and the space action can never disagree. A granted
    /// Sow fires the after-sow trigger just like `SowOneField`; a successful
    /// granted bake dispatches the same post-harvest Bake event as ordinary
    /// baking, without treating the granted action as another worker action.
    /// B131 装備品揃え's granted minor plays through the shared play pipeline
    /// (`Detail::PlayMinor`) at normal cost from hand, with
    /// `is_improvement_action` false: per Compendium v4.1 / BGA #73640 the
    /// grant is not a "Minor Improvement" action, so A109's action gate and
    /// D131's `allow_major_via_minor` never see the play.
    pub(crate) fn execute_granted_action(
        &mut self,
        player: usize,
        action: crate::turn_flow_ops::GrantedActionKind,
        detail: Option<&Detail>,
        trigger_space: Option<Space>,
        parent_continuation: Option<&crate::pending::Continuation>,
    ) -> Result<()> {
        use crate::turn_flow_ops::GrantedActionKind;
        let Some(detail) = detail else {
            // A094 怠惰な種まき: declining a granted unconditional Sow on the
            // owner's own turn owes the follow-up placement. The granted Sow
            // this engine hands out is the unrestricted one, so it is
            // unconditional per the official Appendix p.5 definition.
            if action == GrantedActionKind::Sow {
                self.note_a094_declined_sow(player);
            }
            return Ok(());
        };
        match (action, detail) {
            (GrantedActionKind::BakeBread, Detail::Sow { plantings, bake })
                if plantings.is_empty() && *bake > 0 =>
            {
                bake_bread(&mut self.public.players[player], *bake)?;
                self.dispatch_granted_post_harvest_bake(player)
            }
            (GrantedActionKind::BakeBread, Detail::SowDetailed { plantings, baking })
                if plantings.is_empty() && !baking.is_empty() =>
            {
                bake_allocated(&mut self.public.players[player], baking)?;
                self.dispatch_granted_post_harvest_bake(player)
            }
            (GrantedActionKind::BakeBread, Detail::BakeWithSources { baking })
                if !baking.is_empty() =>
            {
                // A granted bake is not a second worker placement. Keep the
                // optional hooks fail-closed until this parent continuation can
                // represent their choices (decline of the grant remains legal).
                for id in &self.public.players[player].played_cards {
                    if self.card_set.definition(id).is_some_and(|card| {
                        card.effects.iter().any(|effect| {
                        matches!(effect,
                            crate::cards::CardEffect::BeforeBakeOptionalExchange { .. }
                            | crate::cards::CardEffect::BeforeBakeBreadOptionalExchange { .. }
                            | crate::cards::CardEffect::AfterBakeBreadOptionalExchange { .. })
                    })
                    }) {
                        return Err("granted typed bake requires unsupported optional hook".into());
                    }
                }
                let mut next = self.clone();
                let family = next.public.players[player].family;
                next.apply_before_bake_gains_for(player)?;
                baking::bake_registered_sources(
                    next.card_set.card_set(),
                    &mut next.public.players[player],
                    baking,
                )?;
                crate::card_events::settle_family_growth(&mut next, player, family)?;
                next.dispatch_granted_post_harvest_bake(player)?;
                if next.pending.is_some() {
                    return Err("granted typed bake requires unsupported follow-up".into());
                }
                *self = next;
                Ok(())
            }
            (GrantedActionKind::Sow, Detail::Sow { plantings, bake: 0 })
                if !plantings.is_empty() =>
            {
                sow(&mut self.public.players[player], plantings)?;
                let payload = crate::sow_hooks::SowPayload::from_plantings(
                    &self.public.players[player],
                    None,
                    false,
                    plantings,
                    &[],
                );
                self.dispatch_after_sow_with_payload(player, payload)?;
                Ok(())
            }
            (GrantedActionKind::Sow, Detail::SowDetailed { plantings, baking })
                if !plantings.is_empty() && baking.is_empty() =>
            {
                sow(&mut self.public.players[player], plantings)?;
                let payload = crate::sow_hooks::SowPayload::from_plantings(
                    &self.public.players[player],
                    None,
                    false,
                    plantings,
                    &[],
                );
                self.dispatch_after_sow_with_payload(player, payload)?;
                Ok(())
            }
            (
                GrantedActionKind::PlayMinorImprovement,
                detail @ (Detail::PlayMinor { .. }
                | Detail::PlayMinorChoice { .. }
                | Detail::PlayMinorRoundSpaceOrder { .. }),
            ) => {
                // B131 装備品揃え (Equipper): "play 1 minor improvement from
                // hand" after a wood accumulation space (ledger card_text).
                // Normal cost and prerequisites go through the shared
                // `play_validate_pay`, then the ordinary play pipeline;
                // `is_improvement_action` stays false because per Compendium
                // v4.1 / BGA #73640 this grant is not a "Minor Improvement"
                // action (A109's action gate and D131's
                // `allow_major_via_minor` never see the play).
                let order_set = if let Detail::PlayMinorRoundSpaceOrder {
                    card_id,
                    first_payload,
                } = detail
                {
                    Some(selected_round_space_order_card_set(
                        &self.card_set,
                        card_id,
                        *first_payload,
                    )?)
                } else {
                    None
                };
                let active_set = order_set.unwrap_or_else(|| self.card_set.card_set().clone());
                let (card_id, chosen_option) = match detail {
                    Detail::PlayMinor { card_id } => (card_id, None),
                    Detail::PlayMinorChoice { card_id, option } => (card_id, Some(*option)),
                    Detail::PlayMinorRoundSpaceOrder { card_id, .. } => (card_id, None),
                    _ => unreachable!(),
                };
                let Some(card) = self.card_set.definition(card_id).cloned() else {
                    return Err("unknown minor improvement in granted play".into());
                };
                if card.kind != crate::cards::CardKind::MinorImprovement {
                    return Err("granted play requires a minor improvement".into());
                }
                // E005 played through B131's granted play: the normal worker
                // route reaches E005 through the post-work scan, but this
                // granted route has no such scan. Treat it like an ordinary
                // play on the triggering wood accumulation space so 3+ types
                // pause for the owner's choice and 2 or fewer are strict.
                let e005_space = trigger_space.filter(|&space| {
                    crate::on_play_real_actions::is_e005(&card)
                        && matches!(space, Space::Forest | Space::Copse | Space::Grove)
                });
                let e005_owner_choice = crate::on_play_real_actions::can_defer_e005_owner_choice(
                    &card,
                    &self.public.accumulations,
                    self.public.players.len(),
                );
                let is_order_choice = matches!(detail, Detail::PlayMinorRoundSpaceOrder { .. });
                if !is_order_choice
                    && matches!(
                        detail,
                        Detail::PlayMinor { .. } | Detail::PlayMinorChoice { .. }
                    )
                    && card.effects.iter().any(|effect| {
                        matches!(
                            effect,
                            crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads { .. }
                        )
                    })
                {
                    return Err("round-space order choice requires PlayMinorRoundSpaceOrder".into());
                }
                let choice_options = card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::OnPlayChoiceGain { options } => Some(options.clone()),
                    _ => None,
                });
                let return_stables_spec = card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::OnPlayReturnStablesForGood {
                        max_stables,
                        good,
                        amount_per_stable,
                    } => Some((*max_stables, *good, *amount_per_stable)),
                    _ => None,
                });
                let has_choice = choice_options.is_some()
                    || crate::cards::has_minor_choice(&card)
                    || return_stables_spec.is_some();
                if has_choice && chosen_option.is_none() && !is_order_choice {
                    return Err(
                        "card requires a choice: use PlayMinorChoice with the chosen option".into(),
                    );
                }
                if !has_choice && chosen_option.is_some() {
                    return Err("granted play minor has no on-play choice".into());
                }
                if let Some(option) = chosen_option {
                    if let Some(options) = &choice_options {
                        if option >= options.len() {
                            return Err("granted play choice index out of range".into());
                        }
                    }
                    if let Some((max_stables, _, _)) = return_stables_spec {
                        if option > max_stables as usize {
                            return Err("granted play choice index out of range".into());
                        }
                        if option > self.public.players[player].occupied_stables() {
                            return Err("not enough stables on farm to return".into());
                        }
                    } else if crate::cards::has_minor_choice(&card) {
                        crate::cards::validate_minor_choice(
                            &card,
                            &self.public.players[player],
                            option,
                        )?;
                    }
                }
                if !self.cards.hands[player].iter().any(|id| id == card_id) {
                    return Err("minor improvement is not in hand".into());
                }
                self.check_night_loot_prereqs(card_id)?;
                crate::cards::play_validate_pay(
                    &active_set,
                    &mut self.cards.hands[player],
                    &mut self.public.players[player],
                    card_id,
                    crate::cards::CardKind::MinorImprovement,
                    self.public.round,
                    0,
                )?;
                let mut ctx = CardMoveCtx {
                    cards: &mut self.cards,
                    players: &mut self.public.players,
                    improvement_market: &mut self.public.improvement_market,
                };
                crate::card_zones::play_from_hand(&mut ctx, player, card_id)
                    .map_err(|e| e.to_string())?;
                self.load_played_card_stacks(player, card_id);
                dispatch_play_with_accumulations_and_space(
                    &active_set,
                    player,
                    card_id,
                    0,
                    &mut self.cards,
                    &mut self.public.players,
                    &mut self.public.card_accumulations,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    self.public.round,
                    crate::model::owned_card_play_spaces(
                        &self.public.used_by_player,
                        &self.public.space_occupancy_ledger,
                        player,
                        card_id,
                        None,
                    ),
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                    &mut self.pending,
                    false, // not a Minor Improvement action (BGA #73640)
                    e005_space,
                    &self.public.accumulations,
                    &mut self.public.card_stacks,
                    &mut self.public.card_uses_game,
                )?;
                if let Some(space) = e005_space {
                    if e005_owner_choice {
                        let parent = parent_continuation.cloned().ok_or_else(|| {
                            "B131 E005 owner choice requires its parent continuation".to_owned()
                        })?;
                        let count = card
                            .effects
                            .iter()
                            .find_map(|effect| match effect {
                                crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count } => Some(u32::from(*count)),
                                _ => None,
                            })
                            .unwrap_or(2);
                        let offered = crate::on_play_real_actions::e005_available_goods(
                            &self.public.accumulations,
                            self.public.players.len(),
                        );
                        let decision_id = self.next_decision_id;
                        self.next_decision_id = decision_id
                            .checked_add(1)
                            .ok_or_else(|| "decision ID overflow".to_owned())?;
                        let card_index = self.public.players[player]
                            .played_cards
                            .iter()
                            .rposition(|id| id == card_id)
                            .unwrap_or(0);
                        let mut child = crate::pending::PendingDecision::new(
                            decision_id,
                            player,
                            crate::pending::PendingKind::NightLoot {
                                source_card: card_id.to_string(),
                                available_goods: offered,
                                count,
                                trigger_space: space,
                            },
                            self.state_hash(),
                            serde_json::json!({
                                "e005_b131_grant": true,
                                "card_index": card_index,
                                "effect_index": 0,
                                "phase": "After",
                            }),
                        );
                        child.continuation = parent;
                        self.pending = Some(child);
                        return Ok(());
                    }
                    self.apply_night_loot_effects(player, card_id, Some(space))?;
                }
                if let Some(option) = chosen_option {
                    if let Some((max_stables, good, amount_per_stable)) = return_stables_spec {
                        crate::cards::apply_return_stables_for_good(
                            &mut self.public.players[player],
                            max_stables,
                            good,
                            amount_per_stable,
                            option,
                        )?;
                    } else if crate::cards::has_minor_choice(&card) {
                        crate::cards::apply_minor_choice(
                            &active_set.definitions,
                            &card,
                            &mut self.public.players[player],
                            option,
                        )?;
                    }
                    if let Some(options) = &choice_options {
                        crate::cards::apply_choice_gain(
                            &mut self.public.players[player],
                            options,
                            option,
                        )?;
                    }
                }
                let num_players = self.public.players.len();
                let mut ctx = CardMoveCtx {
                    cards: &mut self.cards,
                    players: &mut self.public.players,
                    improvement_market: &mut self.public.improvement_market,
                };
                crate::card_zones::handle_post_play_destination(
                    &mut ctx,
                    &active_set,
                    player,
                    card_id,
                    num_players,
                )
                .map_err(|e| e.to_string())
            }
            _ => Err("invalid detail for granted action".into()),
        }
    }

    /// E026 日時計 (Sundial): executes the granted end-of-work-phase "Sow"
    /// action (up to `max_plantings` plantings and, when `allow_bake`, the
    /// optional Bake Bread) without placing a person. Mirrors the canonical
    /// `Space::GrainUtilization` sow/bake sequence while keeping the A073 /
    /// E115 / A115 `PendingKind::GrantedAction` paths untouched.
    pub(crate) fn execute_work_phase_end_sow(
        &mut self,
        player: usize,
        max_plantings: u32,
        allow_bake: bool,
        detail: &Detail,
    ) -> Result<()> {
        match detail {
            Detail::Sow { plantings, bake } => {
                if plantings.len() > max_plantings as usize {
                    return Err("E026 sow plants more fields than the printed cap".into());
                }
                if *bake > 0 && !allow_bake {
                    return Err("E026 sow does not allow baking".into());
                }
                if plantings.is_empty() && *bake == 0 {
                    return Err("must sow or bake".into());
                }
                let sowed = !plantings.is_empty();
                sow(&mut self.public.players[player], plantings)?;
                let payload = sowed.then(|| {
                    crate::sow_hooks::SowPayload::from_plantings(
                        &self.public.players[player],
                        None,
                        false,
                        plantings,
                        &[],
                    )
                });
                if *bake > 0 {
                    self.apply_before_bake_gains_for(player)?;
                    bake_bread(&mut self.public.players[player], *bake)?;
                }
                if let Some(payload) = payload {
                    self.dispatch_after_sow_with_payload(player, payload)?;
                }
                if *bake > 0 {
                    self.dispatch_granted_post_harvest_bake(player)?;
                }
                Ok(())
            }
            Detail::SowDetailed { plantings, baking } => {
                if plantings.len() > max_plantings as usize {
                    return Err("E026 sow plants more fields than the printed cap".into());
                }
                if !baking.is_empty() && !allow_bake {
                    return Err("E026 sow does not allow baking".into());
                }
                if plantings.is_empty() && baking.is_empty() {
                    return Err("must sow or bake".into());
                }
                let sowed = !plantings.is_empty();
                sow(&mut self.public.players[player], plantings)?;
                let payload = sowed.then(|| {
                    crate::sow_hooks::SowPayload::from_plantings(
                        &self.public.players[player],
                        None,
                        false,
                        plantings,
                        &[],
                    )
                });
                if !baking.is_empty() {
                    self.apply_before_bake_gains_for(player)?;
                    bake_allocated(&mut self.public.players[player], baking)?;
                }
                if let Some(payload) = payload {
                    self.dispatch_after_sow_with_payload(player, payload)?;
                }
                if !baking.is_empty() {
                    self.dispatch_granted_post_harvest_bake(player)?;
                }
                Ok(())
            }
            Detail::BakeWithSources { baking } => {
                if !allow_bake {
                    return Err("E026 sow does not allow baking".into());
                }
                if baking.is_empty() {
                    return Err("E026 bake names no oven".into());
                }
                self.apply_before_bake_gains_for(player)?;
                baking::bake_registered_sources(
                    self.card_set.card_set(),
                    &mut self.public.players[player],
                    baking,
                )?;
                self.dispatch_granted_post_harvest_bake(player)?;
                Ok(())
            }
            _ => Err("E026 sow requires a sow detail".into()),
        }
    }

    fn dispatch_granted_post_harvest_bake(&mut self, player: usize) -> Result<()> {
        // The only registered post-harvest Bake effect is A063, an automatic
        // gain. Do not invent another post-work chain or a worker-space use.
        crate::card_events::dispatch_after_harvest_bake_with_accumulations(
            &self.card_set,
            player,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
            &mut self.pending,
            false,
        )?;
        Ok(())
    }

    /// C084 ライ麦飼料 family (A084/C084/D167) and B139 森林科学者: dispatch
    /// the round-end trigger for every player
    /// (`card_events::dispatch_round_end`). Called by `next_worker_or_round`
    /// after the harvest (if any) resolved and before the round counter
    /// advances; each card's own condition gates whether anything happens
    /// (the C084 family only on non-harvest rounds, B139 in every round's
    /// Return Home phase when no wood stands on the board). The live public
    /// accumulation ledger is threaded read-only for B139's board condition.
    pub fn dispatch_round_end(&mut self) -> Result<()> {
        crate::card_events::dispatch_round_end_with_accumulations(
            &self.card_set,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.public.accumulations,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// Owner-specific end-of-work gains, also projected during harvest planning.
    pub(crate) fn dispatch_owner_work_phase_end(&mut self) -> Result<()> {
        crate::card_events::dispatch_work_phase_owner_usage(
            &self.card_set,
            &mut self.public.players,
            &self.public.used_by_player,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
        )
    }

    /// B117 情報屋 / B160 飲み屋の亭主: dispatch the end-of-work-phase trigger
    /// for every player (`card_events::dispatch_work_phase_end`). Called by
    /// `next_worker_or_round` once the round's quota is filled, before the
    /// harvest begins.
    fn dispatch_work_phase_end(&mut self) -> Result<()> {
        // Harvest previews and paused end-of-work offers reach this point
        // before next_worker_or_round. Include the final turn's rebate.
        crate::cards::per_card_generated::d074::close_turn(&mut self.public);
        self.dispatch_owner_work_phase_end()?;
        let family_before: Vec<_> = self.public.players.iter().map(|p| p.family).collect();
        crate::card_events::dispatch_work_phase_end_with_accumulations(
            &self.card_set,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.public.accumulations,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        // A final work-phase receipt (such as B160) can empty B021. Notify
        // listeners before returning home and the ensuing feeding stage.
        for (seat, before) in family_before.into_iter().enumerate() {
            if self.public.players[seat].family > before {
                crate::card_events::settle_family_growth(self, seat, before)?;
            }
        }
        Ok(())
    }

    /// One-shot transactional apply that CANNOT represent a card-effect
    /// interrupt.
    ///
    /// Contract (Issue #268 / R2-P0-2): if the action's post-work card chain
    /// would pause on an Interrupt-phase choice, the call returns a precise
    /// `Err` and the game state is left byte-for-byte unchanged (the pause is
    /// detected on a working clone before any commit). Callers that must
    /// support interrupts use [`Self::apply_with_plans`] and then
    /// `Game::resolve_pending_and_resume`.
    pub fn apply(&mut self, action: Action) -> Result<()> {
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        self.apply_with_harvest_policy(action, &SimpleHarvestDetails)
    }

    /// Apply a worker action while exposing card and round-start decisions to
    /// the caller. Resolve a returned pause with `resolve_pending_and_resume`.
    pub fn apply_with_decisions(&mut self, action: Action) -> Result<Transition> {
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        self.apply_with_plans(action, None, None, &SimpleHarvestDetails)
    }
    /// One-shot apply with an explicit harvest policy. Same interrupt contract
    /// as [`Self::apply`]: a pause is rejected with a precise `Err` and no
    /// state change.
    pub fn apply_with_harvest_policy(
        &mut self,
        action: Action,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<()> {
        self.apply_with_plans_impl(action.canonical_market_detail(), None, None, policy, false)
            .map(|_| ())
    }

    /// Web retains owner E102 offers at the new round without switching
    /// unrelated post-work decisions to a different execution mode.
    pub(crate) fn apply_web_round_boundary(
        &mut self,
        action: Action,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<Transition> {
        self.apply_work_with_pause_options(
            action.canonical_market_detail(),
            None,
            None,
            policy,
            WorkResolution::LiveWebRoundBoundary,
        )
    }

    /// Read-only, transactional validation using the exact same engine path as
    /// `apply`. Human input and AI selections share this validator; it never
    /// modifies `self` and rejects illegal details before any state change.
    pub fn validate_action(&self, action: &Action) -> Result<()> {
        self.probe_action(action).map(|_| ())
    }

    /// The transition and its discarded projection let an interactive caller
    /// quote the resources actually held at the pause, not before the worker.
    pub(crate) fn probe_action(&self, action: &Action) -> Result<(Transition, Self)> {
        let mut projected = self.search_clone();
        let step = projected.apply_with_decisions(action.clone())?;
        Ok((step, projected))
    }

    /// Staged detail query for the active player. See [`DetailHints`].
    pub fn detail_hints(&self, space: Space) -> DetailHints {
        use crate::cards::CardKind;
        let active = self.public.active_player;
        let payer = placement_payer(
            &self.card_set.definitions,
            &self.public.players[active],
            &self.public,
            Some(space),
        );
        let me = payer.as_ref();
        let mut hints = DetailHints::default();
        let plow_legal = |i: usize| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && (me.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(me.farm[j].tile, Tile::Field { .. })))
        };
        let room_legal = |i: usize| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && neighbors(i)
                    .iter()
                    .any(|&j| matches!(me.farm[j].tile, Tile::Room))
        };
        if matches!(space, Space::Farmland | Space::Cultivation) {
            hints.plow_cells = (0..FARM_CELLS).filter(|&i| plow_legal(i)).collect();
            if may_plow_two(me, &self.card_set.definitions) {
                hints.skimmer_plow_pairs = skimmer_plow_pairs(me).collect();
            }
        }
        if matches!(space, Space::FarmExpansion) {
            hints.room_cells = (0..FARM_CELLS).filter(|&i| room_legal(i)).collect();
            hints.stable_cells = (0..FARM_CELLS)
                .filter(|&i| stable_site_available(me, i))
                .collect();
        }
        if space == Space::DayLaborer {
            let mut gains: Vec<(Good, u32)> = Vec::new();
            for id in &me.played_cards {
                if let Some(card) = self.card_set.definition(id) {
                    for effect in &card.effects {
                        if let crate::cards::CardEffect::AfterWorkerRoundGatedGain { rule } = effect
                        {
                            for (_, option) in rule.legal_options(space, self.public.round) {
                                if !gains.contains(&(option.good, option.amount)) {
                                    gains.push((option.good, option.amount));
                                }
                            }
                        }
                    }
                }
            }
            hints.day_laborer_gains = gains;
        }
        if matches!(space, Space::GrainUtilization | Space::Cultivation) {
            hints.sow_fields = (0..FARM_CELLS)
                .filter(|&i| {
                    matches!(
                        me.farm[i].tile,
                        Tile::Field {
                            crop: None,
                            remaining: 0
                        }
                    )
                })
                .chain(wood_sow_cells(me))
                .collect();
            hints.sow_stone_fields = stone_sow_cells(me).collect();
            // D025's existing standard field role can take grain or vegetables.
            // Expose only that field here; the other virtual-field contracts
            // and the wood/stone hint channels remain unchanged.
            hints.sow_d025_fields = me
                .card_fields
                .iter()
                .enumerate()
                .filter(|(_, field)| {
                    field.spec.card_id == "D025"
                        && (me.supply.grain > 0
                            && field.allows_crop(crate::card_field::CardFieldCrop::Grain)
                            || me.supply.vegetable > 0
                                && field.allows_crop(crate::card_field::CardFieldCrop::Vegetable))
                })
                .flat_map(|(index, field)| {
                    field
                        .slots
                        .iter()
                        .enumerate()
                        .filter(|(_, slot)| slot.is_none())
                        .map(move |(slot, _)| card_field_sow_cell(index, slot))
                })
                .collect();
        }
        let occupations = me
            .played_cards
            .iter()
            .filter(|id| {
                self.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .count();
        let hand = &self.cards.hands[active];
        let play_context = crate::cards::CardPlayContext::for_seat(
            &self.card_set.definitions,
            &self.public,
            active,
        );
        let grown = matches!(
            space,
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth
        )
        .then(|| me.clone())
        .filter(|p| self.can_grow_on_room_space(p, space))
        .and_then(|mut p| {
            // Match the checked worker's E092-first/E151-second choice when
            // projecting a family-size-dependent card play.  This is a
            // read-only player copy, so projecting the exception never spends
            // either card's public once-per-game ledger entry.
            let delivery_nurse = !self.field_doctor_growth_available(&p)
                && self.delivery_nurse_growth_available(&p, space);
            let extra_residence_slots = self.d085_residence_slots(&p);
            grow_with_extra_capacity(
                &mut p,
                !delivery_nurse,
                self.public.round,
                extra_residence_slots,
            )
            .ok()
            .map(|()| p)
        });
        let playable = |kind: CardKind, fee: u32| -> Vec<String> {
            hand.iter()
                .filter(|id| {
                    self.card_set.definition(id).is_some_and(|card| {
                        // MultiType (D025) rides the minor-improvement channel
                        // only; the occupation channel keeps exact-kind matching.
                        let channel_matches = card.kind == kind
                            || matches!(
                                (card.kind, kind),
                                (
                                    crate::cards::CardKind::MultiType,
                                    crate::cards::CardKind::MinorImprovement
                                )
                            );
                        channel_matches
                            && crate::cards::can_play_in_context(
                                &self.card_set,
                                card,
                                if card.effects.iter().any(|effect| {
                                    matches!(
                                        effect,
                                        crate::cards::CardEffect::PlayCostPerFamilyMember { .. }
                                    )
                                }) {
                                    grown.as_ref().unwrap_or(me)
                                } else {
                                    me
                                },
                                play_context,
                                fee,
                            )
                            && self.engine_card_prereqs_met(card, active)
                    })
                })
                .cloned()
                .collect()
        };
        match space {
            Space::Lessons => {
                hints.occupations = playable(CardKind::Occupation, u32::from(occupations > 0));
            }
            Space::ExtraLessons => {
                let fee = if self.config.players == 3 || occupations >= 2 {
                    2
                } else {
                    1
                };
                hints.occupations = playable(CardKind::Occupation, fee);
            }
            Space::MajorImprovement => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
                hints.improvements = self
                    .public
                    .improvement_market
                    .iter()
                    .copied()
                    .filter(|&i| {
                        affordable_with_cards(&self.card_set.definitions, me, i, false)
                            || can_exchange_fireplace_for(me, i)
                    })
                    .collect();
            }
            Space::MeetingPlace => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
                hints.improvements = self
                    .public
                    .improvement_market
                    .iter()
                    .copied()
                    .filter(|&i| {
                        crate::cards::major_via_minor_allowed(&self.card_set, &me.played_cards, i)
                            && (affordable_with_cards(&self.card_set.definitions, me, i, true)
                                || can_exchange_fireplace_for(me, i))
                    })
                    .collect();
            }
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
            }
            Space::HouseRedevelopment | Space::FarmRedevelopment => {
                hints.renovation_targets = self
                    .worker_renovation_quotes(space)
                    .into_iter()
                    .map(|quote| quote.target)
                    .collect();
            }
            _ => {}
        }
        hints
    }

    pub(crate) fn worker_renovation_quotes(&self, space: Space) -> Vec<RenovationTargetQuote> {
        if !matches!(space, Space::HouseRedevelopment | Space::FarmRedevelopment) {
            return vec![];
        }
        let player = &self.public.players[self.public.active_player];
        let mut seen_targets = Vec::new();
        let mut quotes = Vec::new();
        for payer in
            candidate_placement_payers(&self.card_set.definitions, player, &self.public, space)
        {
            let boosted = hammer_crusher_boosted(&payer);
            for base_payer in [&payer, &boosted] {
                for quote in work_renovation_quotes(base_payer.as_ref(), &self.card_set) {
                    if !seen_targets.contains(&quote.target) {
                        seen_targets.push(quote.target);
                        quotes.push(quote);
                    }
                }
            }
        }
        quotes
    }

    /// Bounded, read-only fencing suggestions for the active player. It does
    /// not enumerate every connected subset: it offers single- and two-cell
    /// new pastures, one-cell extensions of existing pastures, and the
    /// deterministic splits the default policy already finds. The engine still
    /// validates any submitted construction.
    pub fn fence_hints(&self) -> crate::hints::FenceHints {
        self.fence_hints_for(Space::Fencing)
    }

    pub(crate) fn fence_hints_for(&self, space: Space) -> crate::hints::FenceHints {
        use crate::hints::FenceHints;
        let owner = &self.public.players[self.public.active_player];
        let payer =
            checked_placement_payer(&self.card_set.definitions, owner, &self.public, Some(space));
        let Some(payer) = payer else {
            return FenceHints {
                available_wood: owner.supply.wood,
                available_clay: owner.supply.clay,
                free_fence_wood: owner.free_fence_wood,
                remaining_segments: 15usize.saturating_sub(owner.fence_budget_used()),
                extendable_cells: Vec::new(),
                proposals: Vec::new(),
            };
        };
        Self::fence_hints_for_payer(&payer)
    }

    pub(crate) fn fence_hints_for_payer(p: &Player) -> crate::hints::FenceHints {
        use crate::hints::{FenceHints, FenceProposal};
        let free = p.free_fence_wood;
        let budget = p.fence_material_budget();
        let remaining = 15usize.saturating_sub(p.fence_budget_used());
        let mut proposals: Vec<FenceProposal> = Vec::new();
        let mut extendable = BTreeSet::new();
        for pasture in &p.pastures {
            for &cell in &pasture.cells {
                for adj in neighbors(cell) {
                    if matches!(p.farm[adj].tile, Tile::Empty) {
                        extendable.insert(adj);
                    }
                }
            }
        }
        let touches_existing = |region: &[usize]| {
            region.iter().any(|&i| {
                neighbors(i)
                    .iter()
                    .any(|&j| matches!(p.farm[j].tile, Tile::Pasture { .. }))
            })
        };
        // Splits first: they are rare but important, so never crowd them out.
        if let Some(regions) = split_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, None, "split") {
                proposals.push(proposal);
            }
        }
        if let Some((regions, occupancy)) = split_occupied_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, Some(occupancy), "split") {
                proposals.push(proposal);
            }
        } else if let Some((regions, occupancy)) = general_split_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, Some(occupancy), "split") {
                proposals.push(proposal);
            }
        }
        // Two-cell new pastures: guarantee multi-cell shapes are visible even
        // when there are many single-cell options.
        let mut multi = 0usize;
        for a in 0..FARM_CELLS {
            if multi >= 8 {
                break;
            }
            if !matches!(p.farm[a].tile, Tile::Empty) {
                continue;
            }
            for b in neighbors(a) {
                if multi >= 8 {
                    break;
                }
                if b < a || !matches!(p.farm[b].tile, Tile::Empty) {
                    continue;
                }
                if !p.pastures.is_empty() && !touches_existing(&[a, b]) {
                    continue;
                }
                if let Some(proposal) = fence_proposal(p, budget, vec![vec![a, b]], None, "new") {
                    proposals.push(proposal);
                    multi += 1;
                }
            }
        }
        // Single-cell new pastures, bounded so the dialog stays readable.
        let mut singles = 0usize;
        for i in 0..FARM_CELLS {
            if singles >= 8 {
                break;
            }
            if !matches!(p.farm[i].tile, Tile::Empty) {
                continue;
            }
            if !p.pastures.is_empty() && !touches_existing(&[i]) {
                continue;
            }
            if let Some(proposal) = fence_proposal(p, budget, vec![vec![i]], None, "new") {
                proposals.push(proposal);
                singles += 1;
            }
        }
        FenceHints {
            available_wood: p.supply.wood,
            available_clay: p.supply.clay,
            free_fence_wood: free,
            remaining_segments: remaining,
            extendable_cells: extendable.into_iter().collect(),
            proposals,
        }
    }

    /// Full transactional apply that CAN report a card-effect interrupt.
    ///
    /// Contract (Issue #268): a work action whose post-work card chain hits an
    /// Interrupt-phase choice returns [`Transition::Paused`]; the mid-action
    /// state is committed and the decision (with its typed continuation) is
    /// stored in `Game::pending`. The caller completes the action with
    /// `Game::resolve_pending_and_resume`.
    pub(crate) fn apply_with_plans(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
    ) -> std::result::Result<Transition, String> {
        self.apply_with_plans_impl(
            action.canonical_market_detail(),
            forced,
            forced_breeding,
            policy,
            true,
        )
    }

    /// Shared implementation of the transactional apply. `allow_pause` selects
    /// the interrupt contract: when `true` a pause is committed and returned
    /// (the full API); when `false` a pause is rejected with a precise `Err`
    /// BEFORE any state is committed, leaving the game untouched (the one-shot
    /// `apply`/`apply_with_harvest_policy` API, which cannot represent a paused
    /// state). See [`Self::apply`].
    ///
    /// New requests canonicalize empty market payments before this point.
    /// Replay passes the recorded detail unchanged: wrapped v5 events could
    /// have completed without firing A017. Keep validating the original
    /// transition and its hashes, never retry a mismatched replay.
    pub(super) fn apply_with_plans_impl(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
        allow_pause: bool,
    ) -> std::result::Result<Transition, String> {
        self.apply_work_with_pause_options(
            action,
            forced,
            forced_breeding,
            policy,
            WorkResolution::Live { allow_pause },
        )
    }

    // Work effects can change the actual final placement (for example E003
    // returns one of the workers). Strict replay checks the recorded plan
    // shape only after the work and its effects have run.
    pub(super) fn apply_work_with_pause_options(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
        resolution: WorkResolution,
    ) -> std::result::Result<Transition, String> {
        let (allow_pause, offer_trigger_order) = match resolution {
            WorkResolution::Live { allow_pause } => (allow_pause, allow_pause),
            WorkResolution::ReplayPaused {
                offer_trigger_order,
            } => (true, offer_trigger_order),
            WorkResolution::ReplayWebWaresSalesman | WorkResolution::ReplayWebC167 => (true, false),
            WorkResolution::LiveWebRoundBoundary | WorkResolution::ReplayComplete => (false, false),
        };
        let player = self.public.active_player;
        // A144 係争物取り扱人: snapshot farm counts before the action runs so
        // the commit paths below can settle milestone claims on the
        // post-action state (see `crate::a144_milestone`).
        let a144_before = crate::a144_milestone::snapshot(self);
        // A before-work pause must not commit an impossible typed bake.
        // Ordinary standalone Grain Utilization and C140's exact minor-action
        // substitution have distinct legal sites. Other wrappers cannot turn
        // this into an arbitrary bake or relocation protocol.
        if let Some(baking) = source_baking_detail(&action.detail) {
            if baking.is_empty() {
                return Err("typed baking requires a standalone Grain Utilization bake".into());
            }
            let standalone = matches!(&action.detail, Detail::BakeWithSources { .. });
            let c140 = (standalone
                && matches!(
                    action.space,
                    Space::MeetingPlace | Space::MajorImprovement | Space::HouseRedevelopment
                ))
                || (action.space == Space::HouseRedevelopment
                    && matches!(&action.detail,
                        Detail::WithConstructionPayment { detail, payment:
                            ConstructionPayment::Renovation | ConstructionPayment::RenovationTo { .. }
                        } if matches!(detail.as_ref(), Detail::BakeWithSources { .. })));
            let mut quote = self.clone();
            quote.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
            if c140 {
                // Reuse the real worker's C140 ownership, renovation payment,
                // and registered allocation checks on a disposable clone.
                quote.execute_work(player, &action)?;
            } else if standalone && action.space == Space::GrainUtilization {
                quote.apply_before_bake_gains_for(player)?;
                quote.preview_registered_baking(player, baking)?;
            } else {
                return Err("typed baking requires a standalone Grain Utilization bake".into());
            }
        }
        let action = self.canonical_typed_action(&action)?.unwrap_or(action);

        // E053 ボアスピア: the per-action boar-conversion ledger only ever
        // holds boars gained by the action currently executing. Clear any
        // leftovers from harvest-path placements (e.g. B165's before-harvest
        // boar grant) before the action runs, so a stale count can never
        // reopen the owner's optional conversion on a later work action.
        self.public.players[player].boars_gained_pending_convert = 0;

        let typed_action = self.typed_card_action(&action)?;
        let board_space = (typed_action.is_none()
            && !matches!(action.detail, Detail::UseCardActionSpace { .. }))
        .then_some(action.space);
        if !self.lasso_allows(player, board_space) {
            return Err("B024 requires a livestock market".into());
        }

        // Typed card spaces use the same access/toll gate as their enumeration;
        // legacy registry-only actions retain their original protocol.
        if let Some((space, card_id)) = typed_action {
            self.validate_typed_card_space(
                player,
                space,
                &card_id,
                action.detail.card_space_choice(),
            )?;
        } else if let Detail::UseCardActionSpace { card_id } = &action.detail {
            let actor_supply = &self.public.players[player].supply;
            self.public
                .card_action_spaces
                .can_use_space(card_id, player, actor_supply, &self.card_action_board())
                .map_err(|e| format!("{e:?}"))?;
        } else if !self.available_spaces().contains(&action.space)
            && !self.passive_shared_space_allowed(player, action.space)
        {
            return Err(format!("illegal space {:?}", action.space));
        }
        // A before-work effect can suspend before the regular detail guard.
        // Never expose such a decision for an unowned two-field action.
        if matches!(action.detail, Detail::CultivateTwo { .. })
            && !may_plow_two(&self.public.players[player], &self.card_set.definitions)
        {
            return Err("cultivation details required".into());
        }
        let mut next = self.clone();
        let record = self.record_events;
        let before = if record {
            self.state_hash()
        } else {
            String::new()
        };
        // The event budget guards against unbounded effect chains WITHIN one
        // action, so each action starts from the full budget again.
        next.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        // C056 給餌柵 (Feed Fence): the owner chooses explicitly whether one
        // stable of this Build action is paid with 1 clay instead of 2 wood.
        // The choice pauses before execution and resumes with the recorded
        // ConstructionPayment, so neither path silently spends clay.
        if allow_pause
            && self.pending.is_none()
            && action.space == Space::FarmExpansion
            && self.public.players[player]
                .played_cards
                .iter()
                .any(|id| id == "C056")
        {
            if let Detail::Build { stables, .. } = &action.detail {
                if !stables.is_empty() {
                    let owner = &self.public.players[player];
                    let can_clay = owner.supply.clay >= 1;
                    let can_wood = owner.supply.wood >= 2 * stables.len() as u32;
                    if can_clay || can_wood {
                        let payload = serde_json::json!({
                            "type": "c056_stable_cost_choice",
                            "can_clay": can_clay,
                            "can_wood": can_wood,
                        });
                        let decision = crate::pending::PendingDecision::new(
                            0,
                            player,
                            crate::pending::PendingKind::Custom {
                                source_card: "C056".into(),
                                payload: payload.clone(),
                            },
                            String::new(),
                            payload,
                        );
                        crate::a144_milestone::settle(&mut next, &a144_before);
                        return self.commit_before_work_pause_decision(
                            next,
                            Box::new(decision),
                            player,
                            &action,
                            &forced,
                            &forced_breeding,
                            0,
                            crate::pending::BeforeWorkStage::Actor,
                            0,
                            before,
                            record,
                        );
                    }
                }
            }
        }
        // B109 紙すき (Paper Maker): on the live Web path the printed
        // "right before playing an occupation" payment is offered before the
        // occupation cost or on-play effects are applied. Answering resumes
        // the stored BeforeWork action; non-Web paths retain the established
        // post-play offer path.
        if next.pending.is_none() && !B109_PRE_OFFER_VALIDATION.with(|flag| flag.get()) {
            let new_occupation = match &action.detail {
                Detail::PlayOccupation { card_id }
                | Detail::PlayOccupationChoice { card_id, .. }
                | Detail::PlayOccupationWithRoundSpaces { card_id, .. } => Some(card_id.as_str()),
                _ => None,
            };
            if let Some(new_card_id) = new_occupation {
                if next
                    .card_set
                    .definition(new_card_id)
                    .is_some_and(|def| def.kind == crate::cards::CardKind::Occupation)
                    && next.cards.hands[player].iter().any(|id| id == new_card_id)
                {
                    let b109_terms = next.public.players[player]
                        .played_cards
                        .iter()
                        .find_map(|id| {
                            let def = next.card_set.definition(id)?;
                            def.effects.iter().find_map(|effect| match effect {
                                crate::cards::CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                                    give,
                                    give_amount,
                                    food_per_occupation,
                                } => Some((id.clone(), *give, *give_amount, *food_per_occupation)),
                                _ => None,
                            })
                        });
                    let occ_before = next.public.players[player]
                        .played_cards
                        .iter()
                        .filter(|id| {
                            id.as_str() != new_card_id
                                && next.card_set.definition(id).is_some_and(|def| {
                                    def.kind == crate::cards::CardKind::Occupation
                                })
                        })
                        .count() as u32;
                    if let Some((b109_id, give, give_amount, food_per_occupation)) = b109_terms {
                        let food_gain = occ_before.saturating_mul(food_per_occupation);
                        if food_gain > 0
                            && next.public.players[player].supply.get(give) >= give_amount
                        {
                            let legal = B109_PRE_OFFER_VALIDATION.with(|flag| {
                                flag.set(true);
                                let legal = next.validate_action(&action).is_ok();
                                flag.set(false);
                                legal
                            });
                            if !legal {
                                return Err("illegal occupation play cannot offer B109".into());
                            }
                            let payload = serde_json::json!({
                                "type": "after_worker_optional",
                                "card": "B109",
                                "action": "optional_food_per_occupation",
                                "cost_good": give,
                                "cost_amount": give_amount,
                                "food_gain": food_gain,
                                "b109_pre_play": true,
                            });
                            let decision = crate::pending::PendingDecision::new(
                                0,
                                player,
                                crate::pending::PendingKind::Custom {
                                    source_card: b109_id,
                                    payload: payload.clone(),
                                },
                                String::new(),
                                payload,
                            );
                            crate::a144_milestone::settle(&mut next, &a144_before);
                            let paused = self.commit_before_work_pause_decision(
                                next,
                                Box::new(decision),
                                player,
                                &action,
                                &forced,
                                &forced_breeding,
                                0,
                                crate::pending::BeforeWorkStage::Actor,
                                0,
                                before,
                                record,
                            )?;
                            if allow_pause
                                || matches!(resolution, WorkResolution::LiveWebRoundBoundary)
                            {
                                return Ok(paused);
                            }
                            return self.finish_automatic_work_choices(paused, resolution, policy);
                        }
                    }
                }
            }
        }
        // Before-work card triggers (e.g., D017 Drill Harrow: optional plow before
        // unconditional Sow). Runs BEFORE `execute_work` so the action sees the
        // modified board/supply after resolution.
        if next.card_set.enabled() {
            if let Some((before_decision, next_stage, next_card_index, next_owner)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &action,
                    &next.public.players,
                    &next.cards.hands,
                    &next.public.improvement_market,
                    next.public.round,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    crate::pending::BeforeWorkStage::Actor,
                    0,
                    0,
                    next.public.workers_placed[player] + 1,
                )?
            {
                next.apply_before_work_offer_effects(&before_decision, player);
                if !allow_pause {
                    let original = self.clone();
                    crate::a144_milestone::settle(&mut next, &a144_before);
                    let result = self
                        .commit_before_work_pause_decision(
                            next,
                            Box::new(before_decision),
                            player,
                            &action,
                            &forced,
                            &forced_breeding,
                            next_card_index,
                            next_stage,
                            next_owner,
                            before,
                            record,
                        )
                        .and_then(|step| {
                            self.finish_automatic_work_choices(step, resolution, policy)
                        });
                    if result.is_err() {
                        *self = original;
                    }
                    return result;
                }
                crate::a144_milestone::settle(&mut next, &a144_before);
                return self.commit_before_work_pause_decision(
                    next,
                    Box::new(before_decision),
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    next_card_index,
                    next_stage,
                    next_owner,
                    before,
                    record,
                );
            }
        }
        let mut already_executed_worker = false;
        let mut before_worker_player = self.public.players[player].clone();
        if next.card_set.enabled() {
            if let Some((card_id, choice_options, bonus_good, bonus_amount)) =
                pre_worker_most_recent_round_choice(
                    &next.card_set.definitions,
                    &next.public.players[player],
                    &next.public,
                    action.space,
                )
            {
                let card_id: &str = card_id.as_str();
                // Validate that `action` succeeds with at least one offered
                // building-resource choice + the fixed bonus good BEFORE any
                // pause or state mutation, so illegal details fail closed.
                let mut first_err: Option<String> = None;
                let mut first_viable: Option<Good> = None;
                for opt in &choice_options {
                    let mut trial = next.clone();
                    trial.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
                    let Some(after_bonus) = trial.public.players[player]
                        .supply
                        .get(bonus_good)
                        .checked_add(bonus_amount)
                    else {
                        first_err.get_or_insert_with(|| "resource overflow".to_string());
                        continue;
                    };
                    let Some(after_choice) = trial.public.players[player]
                        .supply
                        .get(opt.good)
                        .checked_add(opt.amount)
                    else {
                        first_err.get_or_insert_with(|| "resource overflow".to_string());
                        continue;
                    };
                    trial.public.players[player]
                        .supply
                        .set(bonus_good, after_bonus);
                    trial.public.players[player]
                        .supply
                        .set(opt.good, after_choice);
                    let trial_before = trial.public.players[player].clone();
                    match trial.execute_growth_checked_worker(&trial_before, &action) {
                        Ok(()) => {
                            if first_viable.is_none() {
                                first_viable = Some(opt.good);
                            }
                        }
                        Err(err) => {
                            if first_err.is_none() {
                                first_err = Some(err);
                            }
                        }
                    }
                }
                let Some(viable_good) = first_viable else {
                    return Err(first_err.unwrap_or_else(|| {
                        "no valid building resource choice for E105".to_string()
                    }));
                };
                let gain_options: Vec<crate::pending::GainOption> = choice_options
                    .iter()
                    .filter(|opt| opt.per_animal.is_none())
                    .map(|opt| crate::pending::GainOption {
                        good: opt.good,
                        amount: opt.amount,
                    })
                    .collect();
                if allow_pause && !matches!(resolution, WorkResolution::ReplayComplete) {
                    let decision = crate::pending::PendingDecision::new(
                        0,
                        player,
                        crate::pending::PendingKind::ChooseGain {
                            source_card: card_id.to_owned(),
                            options: gain_options,
                        },
                        String::new(),
                        serde_json::json!({
                            "card": card_id,
                            "phase": "BeforeWork",
                            "bonus_good": bonus_good,
                            "bonus_amount": bonus_amount,
                        }),
                    );
                    return self.commit_before_work_pause_decision(
                        next,
                        Box::new(decision),
                        player,
                        &action,
                        &forced,
                        &forced_breeding,
                        usize::MAX,
                        crate::pending::BeforeWorkStage::Actor,
                        0,
                        before,
                        record,
                    );
                }
                // Headless `apply()` / `ReplayComplete` / `LiveWebRoundBoundary`:
                // grant the first viable building-resource choice + fixed bonus
                // good directly BEFORE `execute_growth_checked_worker` so both
                // affordability and replay hashes stay exact with no pause.
                let chosen_opt = gain_options
                    .iter()
                    .find(|opt| opt.good == viable_good)
                    .expect("viable_good came from gain_options");
                let player_state = &mut next.public.players[player];
                let after_bonus = player_state
                    .supply
                    .get(bonus_good)
                    .checked_add(bonus_amount)
                    .ok_or("resource overflow")?;
                let after_choice = player_state
                    .supply
                    .get(chosen_opt.good)
                    .checked_add(chosen_opt.amount)
                    .ok_or("resource overflow")?;
                player_state.supply.set(bonus_good, after_bonus);
                player_state.supply.set(chosen_opt.good, after_choice);
                if chosen_opt.good == Good::Grain {
                    crate::card_events::settle_game_grain_receipt(
                        &mut next,
                        player,
                        chosen_opt.amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                if bonus_good == Good::Grain {
                    crate::card_events::settle_game_grain_receipt(
                        &mut next,
                        player,
                        bonus_amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                before_worker_player = next.public.players[player].clone();
                crate::card_events::consume_budget(&mut next.event_budget)?;
                crate::card_events::check_card_use(
                    &mut next.public.card_uses,
                    card_id,
                    crate::registry::EventKind::WorkerPlaced,
                    next.card_use_limits
                        .get(card_id)
                        .copied()
                        .unwrap_or(u32::MAX),
                )?;
                next.execute_growth_checked_worker(&before_worker_player, &action)?;
                already_executed_worker = true;
            }
        }
        if !already_executed_worker {
            next.execute_growth_checked_worker(&self.public.players[player], &action)?;
        }
        let (card_transition, pause_step) = if let Some(play_pending) = next.pending.take() {
            // C146 工房の助手: play-time pair placement (or a B109 offer
            // pre-empting it on the same occupation play) occurs before the
            // post-work chain has started. Resume at AfterCardPlay instead of
            // AfterWorker/Interrupt so later AfterWorker After-phase triggers
            // (such as A168) still run in canonical order after placement.
            let prev_played_len = self.public.players[player].played_cards.len();
            let c146_played_this_action = next.public.players[player]
                .played_cards
                .iter()
                .skip(prev_played_len)
                .any(|id| {
                    next.card_set.definition(id).is_some_and(|card| {
                        card.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                crate::cards::CardEffect::OnPlayPlaceResourcePairsOnImprovements
                            )
                        })
                    })
                });
            let step = if matches!(
                &play_pending.kind,
                crate::pending::PendingKind::PlaceResourcePairsOnCard { .. }
            ) || (matches!(
                &play_pending.kind,
                crate::pending::PendingKind::Custom { source_card, .. }
                    if source_card == "B109"
            ) && c146_played_this_action)
            {
                crate::pending::ChainStep::AfterCardPlay
            } else {
                crate::pending::ChainStep::AfterWorker
            };
            (Transition::Paused(Box::new(play_pending)), Some(step))
        } else {
            next.apply_post_work_card_effects(
                player,
                &action,
                &before_worker_player,
                PostWorkMode::Commit(offer_trigger_order),
                &self.public.accumulations,
                &self.public.animal_accumulations,
            )?
        };
        let (card_transition, pause_step) =
            next.defer_last_work_occupation_offer(player, card_transition, pause_step);
        match card_transition {
            Transition::Completed => {}
            Transition::Paused(pending)
                if !allow_pause
                    && !(matches!(resolution, WorkResolution::LiveWebRoundBoundary)
                        && pending.player == 0
                        && pending.wares_salesman_options().is_some()) =>
            {
                // R2-P0-2 / PR #392 headless contract: `apply` /
                // `apply_with_harvest_policy` cannot represent a paused state.
                // A decision with a deterministic, legal default (the A-deck
                // after_worker_space cards, whose handlers only offer legal
                // options) is instead committed and resolved with that default
                // inside this same transaction — so the AI, headless runners
                // and batch simulations never stall on it. The default travels
                // as a real `pending_resolution` event, so replay and the
                // re-run hash stay exact. Every other decision keeps the
                // precise Err below: `next` is NOT committed, so the game is
                // byte-for-byte unchanged.
                let original = self.clone();
                let post_work_stamp = if pending.c167_cattle_buyer_offer().is_some() {
                    if matches!(resolution, WorkResolution::LiveWebRoundBoundary)
                        && pending.player == 0
                    {
                        PostWorkStamp::WebC167
                    } else {
                        PostWorkStamp::Default
                    }
                } else {
                    PostWorkStamp::from_headless(action.space, &pending)
                };
                crate::a144_milestone::settle(&mut next, &a144_before);
                let result = self
                    .commit_pause_decision(
                        next,
                        pending,
                        player,
                        &action,
                        &forced,
                        &forced_breeding,
                        pause_step,
                        before,
                        record,
                        post_work_stamp,
                    )
                    .and_then(|step| self.finish_automatic_work_choices(step, resolution, policy));
                if result.is_err() {
                    *self = original;
                }
                return result;
            }
            Transition::Paused(pending) => {
                // Preserve the original headless post-work entry in replayed saves.
                let post_work_stamp = if pending.c167_cattle_buyer_offer().is_some() {
                    match resolution {
                        WorkResolution::ReplayWebC167 => PostWorkStamp::WebC167,
                        WorkResolution::ReplayPaused {
                            offer_trigger_order: false,
                        } => PostWorkStamp::Default,
                        _ if offer_trigger_order => PostWorkStamp::None,
                        _ => PostWorkStamp::from_headless(action.space, &pending),
                    }
                } else if matches!(
                    resolution,
                    WorkResolution::LiveWebRoundBoundary | WorkResolution::ReplayWebWaresSalesman
                ) && pending.player == 0
                    && pending.wares_salesman_options().is_some()
                {
                    PostWorkStamp::WebWaresSalesman
                } else if offer_trigger_order {
                    PostWorkStamp::None
                } else {
                    PostWorkStamp::from_headless(action.space, &pending)
                };
                if !offer_trigger_order && post_work_stamp == PostWorkStamp::None {
                    return Err("recorded automatic post-work mode did not bypass an order".into());
                }
                crate::a144_milestone::settle(&mut next, &a144_before);
                let transition = self.commit_pause_decision(
                    next,
                    pending,
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    pause_step,
                    before,
                    record,
                    post_work_stamp,
                )?;
                return Ok(transition);
            }
        }
        // Commit the placement (board space or card action space).
        let typed_commit =
            next.commit_typed_card_action(player, &action, &self.public.players[player])?;
        if !typed_commit {
            if let Detail::UseCardActionSpace { card_id } = &action.detail {
                next.commit_card_action_space_placement(player, card_id);
            } else {
                // A025 Bassinet: consume the once-per-round ability when this
                // placement enters the round's first non-accumulating space through
                // the shared-entry exception, then run the shared space/worker
                // bookkeeping (chronological-first record, occupants, used set).
                next.consume_bassinet_share(player, action.space);
                next.consume_c150_share(player, action.space);
                next.commit_work_action(player, &action)?;
                next.record_work_phase_commit(player, action.space, &self.public.players[player]);
            }
        }
        // Post-work farm changes must also settle before returning-home and harvest.
        crate::a144_milestone::settle(&mut next, &a144_before);
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        if let Some(transition) = next.pause_at_night_school()? {
            crate::validation::check_full(&next)?;
            if forced.is_some() || forced_breeding.is_some() {
                return Err("harvest plans precede the Night-School Student decision".into());
            }
            if matches!(resolution, WorkResolution::ReplayComplete) {
                return Err("recorded Night-School Student decision is missing".into());
            }
            crate::a144_milestone::settle(&mut next, &a144_before);
            if record {
                next.log.events.push(Event {
                    player: Some(player),
                    kind: "work".into(),
                    payload: serde_json::to_value(RecordedAction::Work {
                        player,
                        action,
                        harvest_plans: None,
                        breeding_plans: None,
                    })
                    .map_err(|error| error.to_string())?,
                    before,
                    after: next.state_hash(),
                });
            }
            if allow_pause || matches!(resolution, WorkResolution::LiveWebRoundBoundary) {
                *self = next;
                return Ok(transition);
            }
            let transition = next.finish_automatic_work_choices(transition, resolution, policy)?;
            *self = next;
            return Ok(transition);
        }
        if matches!(resolution, WorkResolution::ReplayComplete)
            && (forced.is_some() != will_harvest || forced_breeding.is_some() != will_harvest)
        {
            return Err("replay harvest decisions missing or unexpected".into());
        }
        if !will_harvest && (forced.is_some() || forced_breeding.is_some()) {
            return Err("harvest plans supplied on non-harvest move".into());
        }
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = forced {
                value
            } else {
                let mut preview = next.clone();
                preview.prepare_pre_harvest()?;
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            preview.prepare_pre_harvest()?;
            let feeding = harvest_plans.as_deref().expect("feeding plans");
            preview.project_prepared_harvest_feeding(feeding)?;
            let plans = if let Some(value) = forced_breeding {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (player, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut player.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::a144_milestone::settle(&mut next, &a144_before);
        crate::validation::check_incremental_or_full(&next, self)?;
        if record {
            let after = next.state_hash();
            next.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload: serde_json::to_value(RecordedAction::Work {
                    player,
                    action,
                    harvest_plans,
                    breeding_plans,
                })
                .map_err(|e| e.to_string())?,
                before,
                after,
            });
        }
        // Unlike post-work offers, B109 opens during occupation play. It
        // becomes answerable only after placement has fully settled.
        if next.pending.as_ref().is_some_and(|pending| {
            pending.is_b109_occupation_offer() && pending.state_hash_before.is_empty()
        }) {
            let action_hash = next.state_hash();
            let pending = next.pending.as_mut().expect("B109 offer exists");
            pending.id = next.next_decision_id;
            next.next_decision_id += 1;
            pending.state_hash_before = action_hash;
        }
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        if !allow_pause && matches!(transition, Transition::Paused(_)) {
            let original = self.clone();
            *self = next;
            let mut current = transition;
            for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                let Transition::Paused(ref pending) = current else {
                    return Ok(current);
                };
                if matches!(resolution, WorkResolution::LiveWebRoundBoundary)
                    && (crate::round_boundary::keep_live_web_round_boundary(pending)
                        || pending.is_human_renovation_owner_choice()
                        || crate::returning_home::is_ale_benches_offer(pending)
                        || crate::returning_home::is_d102_return_stable_offer(pending)
                        || crate::returning_home::is_d102_minor_child(pending)
                        || (pending.player == 0
                            && crate::returning_home::is_returning_home_choice_offer(pending))
                        || (pending.player == 0
                            && crate::returning_home::is_returning_home_optional_payment_offer(
                                pending,
                            ))
                        || pending.asset_value_options().is_some()
                        || (pending.player == 0 && pending.is_optional_tail_offer())
                        || pending.is_d132_exemption_offer()
                        || pending.is_e027_after_harvest_deposit()
                        || pending.c071_sow_options().is_some()
                        || pending.d115_sow_options().is_some()
                        || (pending.player == 0
                            && matches!(
                                &pending.kind,
                                crate::pending::PendingKind::MajorOrMinorImprovementAction { source_card, .. }
                                    if source_card == "C096"
                            ))
                        || (pending.player == 0
                            && matches!(
                                &pending.kind,
                                crate::pending::PendingKind::SowOneField { .. }
                                    | crate::pending::PendingKind::A111RoomBuildRoundFood { .. }
                            ))
                        || (pending.player == 0 && pending.is_b131_minor_grant())
                        || (pending.player == 0
                            && matches!(
                                &pending.kind,
                                crate::pending::PendingKind::BakeBread { source_card, .. }
                                    if source_card == "B108"
                            ))
                        || (pending.player == 0
                            && crate::round_boundary::is_breeding_optional_buy_offer(pending))
                        || (pending.player == 0
                            && matches!(
                                &pending.kind,
                                crate::pending::PendingKind::HarvestDecisionWindow(payload)
                                    if payload.offer.card_id == "D129"
                            ))
                        || (pending.player == 0
                            && matches!(
                                &pending.kind,
                                crate::pending::PendingKind::SpendResource { source_card, optional: true, .. }
                                    if matches!(source_card.as_str(), "D039" | "D073" | "D137")
                            ))
                        || (pending.player == 0
                            && matches!(
                                &pending.kind,
                                crate::pending::PendingKind::Custom { payload, .. }
                                    if payload.get("action").and_then(serde_json::Value::as_str)
                                        == Some("animal_space_leave_one")
                            )))
                {
                    return Ok(current);
                }
                let Some(default) = pending.headless_default_resolution() else {
                    *self = original;
                    return Err("round-start decision requires a player choice".into());
                };
                current = match self.resolve_pending_and_resume(default) {
                    Ok(value) => value,
                    Err(error) => {
                        *self = original;
                        return Err(error);
                    }
                };
            }
            *self = original;
            return Err("round-start decisions did not converge".into());
        }
        *self = next;
        Ok(transition)
    }

    /// Preserve the second E144 question when a CPU's same converter play
    /// first opens E122. Only this actual worker/choice pair has an automatic
    /// first answer here; a human's E122 and unrelated gain choices do not.
    pub(crate) fn wares_salesman_cpu_prefix_default(
        &self,
        pending: &crate::pending::PendingDecision,
    ) -> Option<crate::pending::PendingResolution> {
        use crate::pending::{Continuation, PendingKind, PendingResolution};
        let (
            PendingKind::ChooseGain {
                source_card,
                options,
            },
            Continuation::PostWork {
                player, completion, ..
            },
        ) = (&pending.kind, &pending.continuation)
        else {
            return None;
        };
        if pending.player == 0 || pending.player != *player || source_card != "E122" {
            return None;
        }
        crate::card_events::wares_salesman_work_offer(
            &self.card_set,
            &self.public.players,
            *player,
            &completion.previous_player,
            &completion.action,
        )?;
        options
            .first()
            .cloned()
            .map(|chosen| PendingResolution::ChooseGain { chosen })
    }

    /// Drain deterministic decisions as part of the staged work transaction.
    /// The caller commits the complete result, or restores the pre-work state.
    fn finish_automatic_work_choices(
        &mut self,
        mut step: Transition,
        mode: WorkResolution,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<Transition> {
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Transition::Paused(pending) = &step else {
                return Ok(step);
            };
            if matches!(mode, WorkResolution::LiveWebRoundBoundary)
                && (crate::returning_home::keep_live_web_home_offer(pending)
                    || pending.is_human_renovation_owner_choice()
                    || (pending.player == 0
                        && crate::paper_knife::web_sequence_offer(self, pending).is_some())
                    || pending.asset_value_options().is_some()
                    // Human-owned optional-tail offers stay live at the
                    // Web round boundary instead of being defaulted away
                    // after a CPU prefix offer (e.g. CPU A159 declined,
                    // then the human's A154 opens).
                    || (pending.player == 0 && pending.is_optional_tail_offer())
                    || pending.is_d132_exemption_offer()
                    || pending.is_e027_after_harvest_deposit()
                    || pending.c071_sow_options().is_some()
                    || pending.d115_sow_options().is_some()
                    || (pending.player == 0 && pending.wares_salesman_options().is_some())
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { payload, .. }
                                if payload["type"] == "before_worker_gain_or_exchange"
                        ))
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::PlaceTriggeredReservedStable { .. }
                        ))
                    // E148 怠け者: the human's on-play reservation is an
                    // optional choice Web renders, so keep it live instead of
                    // resolving it with the headless first-candidates default.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::ReserveStablesOnActionSpaces { source_card, .. }
                                if source_card == "E148"
                        ))
                    // E122 小作農 / E163 女パトロン: the human's after-improvement
                    // and after-occupation resource choices are interactive
                    // decisions the Web renders, never headless defaults.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::ChooseGain { source_card, .. }
                                if matches!(source_card.as_str(), "E122" | "E163")
                        ))
                    // E054 密輸品: the optional printed-cost payment for 3 food
                    // is offered to the human instead of being auto-declined.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::SpendResource { source_card, optional: true, .. }
                                if matches!(source_card.as_str(), "E054" | "D039" | "D073" | "D137")
                        ))
                    // E082 不当利得: the optional post-Day-Laborer exchange is
                    // presented to the human owner.
                    || (pending.player == 0 && pending.is_e082_exchange_offer())
                    // A086 調教師: the printed wood/grain on-play choice is
                    // presented to the human instead of auto-granting wood.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::ChooseGain { source_card, .. }
                                if source_card == "A086"
                        ))
                    // A082 労働証明書 / A093 ベッド造り: the optional after-worker
                    // decisions stay open for the human owner.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { payload, .. }
                                if matches!(
                                    payload.get("type").and_then(serde_json::Value::as_str),
                                    Some(
                                        "after_worker_optional_take_building_resource"
                                            | "optional_family_growth_after_room"
                                    )
                                )
                        ))
                    // A091 焼畑農家 / B091 助手の耕作者 / D001 ジグザグ鍬 / E128 馬具屋:
                    // the optional plow is the human owner's choice.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::PlowFields { source_card, .. }
                                if matches!(source_card.as_str(), "A091" | "B091" | "D001" | "E128")
                        ))
                    // A092 養父母: the optional 1-food same-round adoption is
                    // presented to the human owner.
                    || (pending.player == 0 && pending.is_a092_adopt_newborn_offer())
                    // A076 わら粘土: the optional work-phase-start exchange.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { payload, .. }
                                if payload.get("type").and_then(serde_json::Value::as_str)
                                    == Some("a076_work_phase_start_exchange")
                        ))
                    // A096 受注生産職人: the granted Minor Improvement action
                    // from the play-time effect is queued as a round-space
                    // reservation the human must answer.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::RoundSpace { entries, .. }
                                if entries.iter().any(|entry| entry.card_id == "A096")
                        ))
                    // A158 台所の芸術家: the printed 〜できる exchange stays
                    // open for the human owner instead of being auto-declined
                    // when a CPU's Traveling Players use is staged before a
                    // harvest.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { source_card, payload }
                                if source_card == "A158"
                                    && payload.get("type").and_then(serde_json::Value::as_str)
                                        == Some("a158_culinary_artist")
                        ))
                    // A115 森林官: the granted single-field sow is an explicit
                    // human choice in the Web UI.
                    || (pending.player == 0
                        && matches!(&pending.kind, crate::pending::PendingKind::SowOneField { .. }))
                    // A111 壁装飾人: the optional room-construction food
                    // placement is an explicit human choice in the Web UI.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::A111RoomBuildRoundFood { .. }
                        ))
                    // B131 装備品揃え: the optional granted minor play after a
                    // wood accumulation space stays interactive for the human.
                    || (pending.player == 0 && pending.is_b131_minor_grant())
                    // B146/B147: the optional after-worker exchange is the
                    // human owner's choice in the Web UI.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { source_card, payload }
                                if matches!(
                                    (source_card.as_str(), payload["action"].as_str()),
                                    ("B146", Some("discard_for_building_resource"))
                                        | ("B147", Some("optional_pay_good_gain_animal"))
                                )
                        ))
                    // B156: the clay-or-grain choice after Resource Market is
                    // rendered as a ChooseGain decision for the human owner.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::ChooseGain { source_card, .. }
                                if source_card == "B156"
                        ))
                    // B152/B150: the optional same-person follow-up move is
                    // the human owner's choice in the Web UI.
                    || (pending.player == 0
                        && (pending.is_junior_artist_offer() || pending.is_b150_move_offer()))
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::BakeBread { source_card, .. }
                                if source_card == "B108"
                        ))
                    // C125 夜間労働者: the before-work-phase placement is a
                    // round-opening offer the Web renders for the human owner.
                    || (pending.player == 0
                        && crate::round_boundary::is_c125_night_placement(pending))
                    // C124 石材輸入業者: the breeding-phase optional purchase
                    // is the human owner's choice during the staged breeding.
                    || (pending.player == 0
                        && crate::round_boundary::is_breeding_optional_buy_offer(pending))
                    // C126 掘削人 / C131 個人教師 / C142 てき屋: the human
                    // owner's optional after-worker offers are presented by
                    // the Web instead of being auto-declined at the boundary.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { source_card, payload }
                                if matches!(
                                    (source_card.as_str(), payload["action"].as_str()),
                                    ("C126", Some("optional_exchange"))
                                        | ("C131", Some("play_occupation_for_food"))
                                )
                        ))
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { source_card, .. }
                                if source_card == "C142"
                        )
                        && pending.context.get("type").and_then(serde_json::Value::as_str)
                            == Some("after_worker_optional_bundle_gain")))
                    // D039 トリュフスライサー / D073 補給ボート / D137 交易教師: the
                    // optional after-worker purchases are presented to the human
                    // owner instead of being auto-declined.
                    // D138 動物好き: the optional leave-one-animal choice stays
                    // open for the human owner.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { source_card, payload }
                                if source_card == "D138"
                                    && payload.get("action").and_then(serde_json::Value::as_str)
                                        == Some("animal_space_leave_one")
                        ))
                    // D129 材木の名手: the harvest-entry Build Stables / Build
                    // Wood Rooms offer is the human owner's choice.
                    || (pending.player == 0
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::HarvestDecisionWindow(payload)
                                if payload.offer.card_id == "D129"
                        ))
            {
                return Ok(step);
            }
            let default = if (crate::returning_home::is_pre_harvest_offer(pending)
                || crate::returning_home::is_copy_offer(pending)
                || crate::returning_home::is_archway_offer(pending)
                || crate::returning_home::is_straw_hat_offer(pending))
                && HARVEST_ROUNDS.contains(&self.public.round)
            {
                self.plan_automatic_night_school_decline(pending, policy)?
            } else {
                let default = pending.headless_default_resolution().or_else(|| {
                    if matches!(mode, WorkResolution::LiveWebRoundBoundary) {
                        self.wares_salesman_cpu_prefix_default(pending)
                    } else {
                        None
                    }
                });
                #[cfg(test)]
                if default.is_none() {
                    // Test-only diagnostics: do not expose the offered
                    // hand/options or alter the public error contract.
                    let kind = serde_json::to_value(&pending.kind).unwrap_or_default();
                    let tag = kind["kind"].as_str().unwrap_or("unknown");
                    let owner = self.public.players.get(pending.player);
                    let source = kind["source_card"]
                        .as_str()
                        .filter(|id| {
                            owner.is_some_and(|p| {
                                p.played_cards.iter().any(|played| played.as_str() == *id)
                            })
                        })
                        .unwrap_or("not_public");
                    MISSING_HEADLESS_DEFAULT.with(|slot| {
                        *slot.borrow_mut() = Some(format!(
                            "round={} owner={} kind={} public_source={}",
                            self.public.round, pending.player, tag, source
                        ));
                    });
                }
                default.ok_or(
                    "action paused on a pending decision; apply cannot represent an interrupt — use apply_with_plans and Game::resolve_pending_and_resume",
                )?
            };
            step = self.resolve_pending_and_resume(default)?;
        }
        if matches!(step, Transition::Completed) {
            Ok(step)
        } else {
            Err("headless default resolution did not converge".into())
        }
    }

    /// Returns true if `player` owns a `before_bake_bread` card (B067 手押し台車,
    /// D066 陶磁器) that can supply grain before baking AND the player owns a
    /// baking improvement, unlocking `Space::GrainUtilization` even with 0 grain.
    fn can_unlock_bake_before_work(&self, player: usize) -> bool {
        if !self.card_set.enabled() {
            return false;
        }
        let me = &self.public.players[player];
        if me.played_cards.iter().any(|id| id == "C060")
            && [Improvement::ClayOven, Improvement::StoneOven]
                .into_iter()
                .any(|oven| {
                    self.public.improvement_market.contains(&oven)
                        && crate::engine::payable_major_cost(me, oven).is_some()
                })
        {
            return true;
        }
        let has_bake_imp = me.improvements.iter().any(|i| {
            matches!(
                i,
                Improvement::Fireplace2
                    | Improvement::Fireplace3
                    | Improvement::Hearth4
                    | Improvement::Hearth5
                    | Improvement::ClayOven
                    | Improvement::StoneOven
            )
        });
        if !has_bake_imp {
            return false;
        }
        let accum_workers = self.count_player_workers_on_accumulation_spaces(player);
        me.played_cards.iter().any(|cid| {
            self.card_set.definition(cid).is_some_and(|def| {
                def.effects.iter().any(|eff| match eff {
                    crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                        good,
                        amount,
                    } => *good == Good::Grain && *amount > 0 && accum_workers > 0,
                    crate::cards::CardEffect::BeforeBakeOptionalExchange {
                        pay_good,
                        pay_amount,
                        gain_good,
                        gain_amount,
                    } => {
                        *gain_good == Good::Grain
                            && *gain_amount > 0
                            && me.supply.get(*pay_good) >= *pay_amount
                    }
                    crate::cards::CardEffect::BeforeBakeBreadOptionalExchange {
                        give: pay_good,
                        give_amount: pay_amount,
                        receive: gain_good,
                        receive_amount: gain_amount,
                        ..
                    } => {
                        *gain_good == Good::Grain
                            && *gain_amount > 0
                            && me.supply.get(*pay_good) >= *pay_amount
                    }
                    _ => false,
                })
            })
        })
    }

    /// Apply mandatory `before_bake_bread` effects (e.g. B067 手押し台車) for
    /// `player` immediately before a Bake Bread action executes.
    pub(super) fn apply_before_bake_gains_for(&mut self, player: usize) -> Result<()> {
        self.apply_before_bake_gains_with_extra(player, 0)
    }

    /// Variant for a granted Bake Bread action triggered inside `AfterWorker`
    /// before the triggering placement has been committed to
    /// `space_occupant_owner`, allowing the caller to include that worker.
    pub(crate) fn apply_before_bake_gains_with_extra(
        &mut self,
        player: usize,
        extra_accum_workers: u32,
    ) -> Result<()> {
        let accum_workers = self
            .count_player_workers_on_accumulation_spaces(player)
            .saturating_add(extra_accum_workers);
        let round = self.public.round;
        let accumulations = &mut self.public.card_accumulations;
        let uses = &mut self.public.card_uses_game;
        crate::card_events::apply_before_bake_gains(
            &self.card_set,
            &mut self.public.players[player],
            accum_workers,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
            |recipient, good, amount| {
                if good == Good::Grain {
                    crate::card_events::settle_grain_receipt(
                        recipient,
                        accumulations,
                        uses,
                        round,
                        amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
            },
        )
    }

    /// Commit the mid-action state of a paused card-effect decision and stamp
    /// the engine-level metadata (Issue #268): the decision id, the
    /// pre-decision `state_hash_before`, the typed post-work continuation, and
    /// the paused `work` event (whose `after` is the paused hash). Shared by
    /// the pause path (`apply_with_plans`, full interrupt contract) and the
    /// PR #392 headless path (one-shot `apply`, which then resolves a
    /// deterministic default) so the two cannot drift apart.
    #[allow(clippy::too_many_arguments)]
    fn commit_pause_decision(
        &mut self,
        next: Game,
        mut pending: Box<crate::pending::PendingDecision>,
        player: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
        pause_step: Option<crate::pending::ChainStep>,
        before: String,
        record: bool,
        post_work_stamp: PostWorkStamp,
    ) -> Result<Transition> {
        if let Some(context) = pending.context.as_object_mut() {
            context.remove(crate::card_events::BYPASSED_TRIGGER_ORDER);
        }
        // P1-3 FIX (origin/main): capture the pre-action player BEFORE the
        // commit, so the ClayConstruction trigger on resume sees the player
        // without the improvement this action bought.
        let previous_player = self.public.players[player].clone();
        let placement = crate::pending::PlacementSnapshot {
            ordinal: self.public.workers_placed[player] + 1,
            accumulations: self.public.accumulations.clone(),
            animal_accumulations: self.public.animal_accumulations.clone(),
        };
        // P0-1: commit the mid-action state (worker action + partial card
        // effects applied) so resume does not lose mid-action modifications.
        *self = next;
        let decision_id = self.next_decision_id;
        self.next_decision_id += 1;
        pending.id = decision_id;
        let paused_hash = self.state_hash();
        pending.state_hash_before = paused_hash.clone();
        // Build continuation from the pause context (card index, effect index)
        // and the work completion data needed to finish the action.
        let after = pending
            .context
            .get("card_index")
            .and_then(|v| v.as_u64())
            .and_then(|ci| {
                pending
                    .context
                    .get("effect_index")
                    .and_then(|v| v.as_u64())
                    .map(|ei| crate::pending::ChainPosition {
                        card_index: ci as usize,
                        effect_index: ei as usize,
                    })
            })
            .unwrap_or(crate::pending::ChainPosition {
                card_index: 0,
                effect_index: 0,
            });
        // P1-3: pass the actual ChainStep from apply_post_work_card_effects
        // through the pause path.
        let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
        // The phase the pause occurred in: a #270 ChooseTriggerOrder pause
        // records the phase it collected the simultaneous triggers in ("After")
        // in its context; the classic #268 Interrupt pause has none, so it
        // defaults to Interrupt.
        let pause_phase = pending
            .context
            .get("phase")
            .and_then(|v| v.as_str())
            .map(|s| match s {
                "After" => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            })
            .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
        let resume = crate::pending::PostWorkResume {
            step,
            phase: pause_phase,
            after,
            // First segment of the logical action: the space/worker
            // bookkeeping has NOT been applied yet (it happens at
            // completion in `resume_post_work`).
            space_applied: false,
            optional_tail_next: pending
                .context
                .get("optional_tail_next")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u8,
            optional_tail_eligible: crate::pending::optional_tail_eligibility_from_context(
                &pending.context,
            ),
        };
        let completion = Box::new(crate::pending::WorkCompletion {
            action: action.clone(),
            previous_player,
            placement: Some(placement),
            harvest_plans: forced.clone(),
            breeding_plans: forced_breeding.clone(),
            site_manager_baked: false,
            a097_bake_cancelled: false,
            logged_before: if record {
                before.clone()
            } else {
                String::new()
            },
        });
        pending.continuation = crate::pending::Continuation::PostWork {
            player,
            resume,
            completion,
        };
        // Commit the stamped decision to self so it survives.
        self.pending = Some((*pending).clone());
        // Record the work event NOW, with `after` = the paused state.
        // The mid-action state is committed (P0-1), so the event log must
        // be able to reproduce it; the resolution event (logged by
        // `resolve_pending_and_resume`) then chains to the final state.
        if record {
            let mut payload = serde_json::to_value(RecordedAction::Work {
                player,
                action: action.clone(),
                harvest_plans: forced.clone(),
                breeding_plans: forced_breeding.clone(),
            })
            .map_err(|e| e.to_string())?;
            if let Some(marker) = post_work_stamp.marker() {
                payload["Work"][marker] = serde_json::Value::Bool(true);
            }
            self.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload,
                before,
                after: paused_hash,
            });
        }
        Ok(Transition::Paused(pending))
    }

    fn apply_before_work_offer_effects(
        &mut self,
        decision: &crate::pending::PendingDecision,
        player: usize,
    ) {
        if matches!(
            &decision.kind,
            crate::pending::PendingKind::BuildRooms { source_card, .. } if source_card == "D014"
        ) {
            apply_hammer_crusher_gain(&mut self.public.players[player]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_before_work_pause_decision(
        &mut self,
        next: Game,
        mut pending: Box<crate::pending::PendingDecision>,
        player: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
        next_card_index: usize,
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        before: String,
        record: bool,
    ) -> Result<Transition> {
        let previous_player = self.public.players[player].clone();
        let placement = crate::pending::PlacementSnapshot {
            ordinal: self.public.workers_placed[player] + 1,
            accumulations: self.public.accumulations.clone(),
            animal_accumulations: self.public.animal_accumulations.clone(),
        };
        *self = next;
        let decision_id = self.next_decision_id;
        self.next_decision_id += 1;
        pending.id = decision_id;
        let paused_hash = self.state_hash();
        pending.state_hash_before = paused_hash.clone();
        let completion = Box::new(crate::pending::WorkCompletion {
            action: action.clone(),
            previous_player,
            placement: Some(placement),
            harvest_plans: forced.clone(),
            breeding_plans: forced_breeding.clone(),
            site_manager_baked: false,
            a097_bake_cancelled: false,
            logged_before: if record {
                before.clone()
            } else {
                String::new()
            },
        });
        pending.continuation = crate::pending::Continuation::BeforeWork {
            player,
            stage,
            next_owner,
            next_card_index,
            completion,
        };
        self.pending = Some((*pending).clone());
        if record {
            let payload = serde_json::to_value(RecordedAction::Work {
                player,
                action: action.clone(),
                harvest_plans: forced.clone(),
                breeding_plans: forced_breeding.clone(),
            })
            .map_err(|e| e.to_string())?;
            self.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload,
                before,
                after: paused_hash,
            });
        }
        Ok(Transition::Paused(pending))
    }

    /// Resume a work action paused in the before-work card phase, executing
    /// any remaining before-work triggers, then the core work action, post-work
    /// card effects, and worker/round completion.
    pub(crate) fn resume_before_work(
        &mut self,
        player: usize,
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        next_card_index: usize,
        mut completion: crate::pending::WorkCompletion,
        stop_before_harvest: Option<Space>,
    ) -> Result<Transition> {
        if let Some(action) = self.canonical_typed_action(&completion.action)? {
            completion.action = action;
        }
        let a144_before = crate::a144_milestone::snapshot(self);
        let mut next = self.clone();
        if next.card_set.enabled() {
            if let Some((mut decision, next_stage, next_idx, next_next_owner)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &completion.action,
                    &next.public.players,
                    &next.cards.hands,
                    &next.public.improvement_market,
                    next.public.round,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    stage,
                    next_card_index,
                    next_owner,
                    completion
                        .placement
                        .as_ref()
                        .map_or(next.public.workers_placed[player] + 1, |p| p.ordinal),
                )?
            {
                next.apply_before_work_offer_effects(&decision, player);
                let decision_id = next.next_decision_id;
                next.next_decision_id += 1;
                decision.id = decision_id;
                decision.state_hash_before = next.state_hash();
                decision.continuation = crate::pending::Continuation::BeforeWork {
                    player,
                    stage: next_stage,
                    next_owner: next_next_owner,
                    next_card_index: next_idx,
                    completion: Box::new(completion),
                };
                next.pending = Some(decision.clone());
                *self = next;
                return Ok(Transition::Paused(Box::new(decision)));
            }
        }
        let pre_work_player = next.public.players[player].clone();
        let prev_played_len = pre_work_player.played_cards.len();
        let pre_work_accum = next.public.accumulations.clone();
        let pre_work_animal_accum = next.public.animal_accumulations.clone();
        // A097 Freshman: the accepted replacement already played the
        // occupation free; cancel the bake portion while still
        // committing the worker placement exactly once below. The
        // non-bake portion (if any) of the same action still runs.
        if completion.a097_bake_cancelled {
            completion.action =
                next.execute_a097_cancelled_worker(&pre_work_player, &completion.action)?;
        } else {
            next.execute_growth_checked_worker(&pre_work_player, &completion.action)?;
        }
        let (card_transition, pause_step) = if let Some(play_pending) = next.pending.take() {
            (
                Transition::Paused(Box::new(play_pending)),
                Some(crate::pending::ChainStep::AfterWorker),
            )
        } else {
            next.apply_post_work_card_effects(
                player,
                &completion.action,
                &pre_work_player,
                PostWorkMode::Commit(true),
                &pre_work_accum,
                &pre_work_animal_accum,
            )?
        };
        // Preserve the actual post-work claim before any new decision is stamped.
        crate::a144_milestone::settle(&mut next, &a144_before);
        let (card_transition, pause_step) =
            next.defer_last_work_occupation_offer(player, card_transition, pause_step);
        if let Transition::Paused(mut pending) = card_transition {
            let decision_id = next.next_decision_id;
            next.next_decision_id += 1;
            pending.id = decision_id;
            pending.state_hash_before = next.state_hash();
            let after = pending
                .context
                .get("card_index")
                .and_then(|v| v.as_u64())
                .and_then(|ci| {
                    pending
                        .context
                        .get("effect_index")
                        .and_then(|v| v.as_u64())
                        .map(|ei| crate::pending::ChainPosition {
                            card_index: ci as usize,
                            effect_index: ei as usize,
                        })
                })
                .unwrap_or(crate::pending::ChainPosition {
                    card_index: 0,
                    effect_index: 0,
                });
            let c146_played_this_action = next.public.players[player]
                .played_cards
                .iter()
                .skip(prev_played_len)
                .any(|id| {
                    next.card_set.definition(id).is_some_and(|card| {
                        card.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                crate::cards::CardEffect::OnPlayPlaceResourcePairsOnImprovements
                            )
                        })
                    })
                });
            let step = if pause_step == Some(crate::pending::ChainStep::AfterWorker)
                && (matches!(
                    &pending.kind,
                    crate::pending::PendingKind::PlaceResourcePairsOnCard { .. }
                ) || (matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, .. }
                        if source_card == "B109"
                ) && c146_played_this_action))
            {
                crate::pending::ChainStep::AfterCardPlay
            } else {
                pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker)
            };
            let pause_phase = pending
                .context
                .get("phase")
                .and_then(|v| v.as_str())
                .map(|s| match s {
                    "After" => crate::card_events::TriggerPhase::After,
                    _ => crate::card_events::TriggerPhase::Interrupt,
                })
                .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
            let mut updated_completion = completion;
            updated_completion.previous_player = pre_work_player;
            pending.continuation = crate::pending::Continuation::PostWork {
                player,
                resume: crate::pending::PostWorkResume {
                    step,
                    phase: pause_phase,
                    after,
                    space_applied: false,
                    optional_tail_next: pending
                        .context
                        .get("optional_tail_next")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as u8,
                    optional_tail_eligible: crate::pending::optional_tail_eligibility_from_context(
                        &pending.context,
                    ),
                },
                completion: Box::new(updated_completion),
            };
            next.pending = Some((*pending).clone());
            *self = next;
            return Ok(Transition::Paused(pending));
        }
        // Commit the placement (board space or card action space).
        let typed_commit =
            next.commit_typed_card_action(player, &completion.action, &pre_work_player)?;
        if !typed_commit {
            if let Detail::UseCardActionSpace { card_id } = &completion.action.detail {
                next.commit_card_action_space_placement(player, card_id);
            } else {
                next.consume_bassinet_share(player, completion.action.space);
                next.consume_c150_share(player, completion.action.space);
                next.commit_work_action(player, &completion.action)?;
                next.record_work_phase_commit(player, completion.action.space, &pre_work_player);
            }
        }
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        if let Some(space) = stop_before_harvest {
            if !will_harvest || completion.action.space != space {
                return Err("expected the specified final worker before harvest".into());
            }
            *self = next;
            return Ok(Transition::Completed);
        }
        let policy = crate::harvest::SimpleHarvestDetails;
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
                preview.prepare_pre_harvest()?;
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            let feeding = harvest_plans.as_deref().expect("feeding plans");
            preview.prepare_pre_harvest()?;
            preview.project_prepared_harvest_feeding(feeding)?;
            let plans = if let Some(value) = completion.breeding_plans {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (p, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut p.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::validation::check_incremental_or_full(&next, self)?;
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        *self = next;
        Ok(transition)
    }

    /// An occupation may open B109 during the core action. At the last worker,
    /// the decision must finish before harvest or the next round, not afterwards.
    fn defer_last_work_occupation_offer(
        &mut self,
        player: usize,
        transition: Transition,
        step: Option<crate::pending::ChainStep>,
    ) -> (Transition, Option<crate::pending::ChainStep>) {
        if matches!(transition, Transition::Completed)
            && self.pending.as_ref().is_some_and(|pending| {
                pending.is_b109_occupation_offer() && pending.state_hash_before.is_empty()
            })
            && self
                .public
                .workers_placed
                .iter()
                .zip(&self.public.work_quota)
                .enumerate()
                .all(|(seat, (&placed, &quota))| placed + u8::from(seat == player) == quota)
        {
            let pending = self.pending.take().expect("B109 offer just checked");
            return (
                Transition::Paused(Box::new(pending)),
                Some(crate::pending::ChainStep::FinishPlacement),
            );
        }
        (transition, step)
    }

    /// Does the current placement finish a round that includes a harvest?
    /// The UI uses this to pause before the harvest choices are committed.
    pub fn will_harvest_after_work(&self) -> bool {
        if self.public.finished {
            return false;
        }
        let mut placed = self.public.workers_placed.clone();
        placed[self.public.active_player] += 1;
        placed == self.public.work_quota && HARVEST_ROUNDS.contains(&self.public.round)
    }

    /// Read-only harvest preview for an explicitly chosen final placement.
    /// The result contains public information only; the internal preview
    /// retains hidden data but is never sent to the browser.
    pub fn preview_harvest(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState> {
        self.preview_harvest_with_furrows(action, feeding, None)
    }

    /// Preview final-worker harvest with an explicit D003 planting already
    /// chosen by the player. None preserves the existing headless decline.
    pub(crate) fn preview_harvest_with_furrows(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        planting: Option<&Plant>,
    ) -> Result<PublicState> {
        self.preview_harvest_with_card_details(action, feeding, planting, None, None)
    }

    /// Preview a real, explicit optional construction decision on a discarded copy.
    /// No payment is guessed for a missing choice.
    pub fn preview_harvest_with_construction(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        choice: &crate::pending::PendingResolution,
    ) -> Result<PublicState> {
        self.preview_harvest_with_card_details(action, feeding, None, Some(choice), None)
    }

    /// A present owner-plow selection is explicit: zero positions decline,
    /// one position accepts. No selection retains the headless default.
    pub(crate) fn preview_harvest_with_card_details(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
        planting: Option<&Plant>,
        construction: Option<&crate::pending::PendingResolution>,
        plow: Option<(crate::pending::OwnerPlowSource, &[usize])>,
    ) -> Result<PublicState> {
        self.preview_final_work_for_harvest(action, planting, construction, plow)?
            .project_harvest_after_final_work(feeding)
    }

    pub(crate) fn preview_final_work_for_harvest(
        &self,
        action: &Action,
        planting: Option<&Plant>,
        mut construction: Option<&crate::pending::PendingResolution>,
        plow: Option<(crate::pending::OwnerPlowSource, &[usize])>,
    ) -> Result<Self> {
        use crate::pending::OwnerPlowSource;
        let paid_plow = plow
            .filter(|(source, _)| *source == OwnerPlowSource::SeedAlmanac)
            .map(|(_, sites)| sites);
        let mut worker_plow = plow.filter(|(source, _)| *source != OwnerPlowSource::SeedAlmanac);
        let action = self
            .canonical_typed_action(action)?
            .unwrap_or_else(|| action.clone());
        let id = self.public.active_player;
        if !self.will_harvest_after_work()
            || (!self.available_spaces().contains(&action.space)
                && !self.passive_shared_space_allowed(id, action.space))
        {
            return Err("not a legal last placement before harvest".into());
        }
        let a144_before = crate::a144_milestone::snapshot(self);
        let mut next = self.clone();
        let id = next.public.active_player;
        let action = &action.clone().canonical_market_detail();
        next.execute_growth_checked_worker(&self.public.players[id], action)?;
        // The D002 renovation or decline must precede harvest. Preserve the
        // old headless default only when no explicit Web choice was supplied.
        let has_dwelling_plan = |p: &Player| p.played_cards.iter().any(|id| id == "D002");
        let grants_dwelling_plan = !has_dwelling_plan(&self.public.players[id])
            && has_dwelling_plan(&next.public.players[id])
            && next.card_set.definition("D002").is_some_and(|card| {
                crate::on_play_real_actions::can_defer_dwelling_plan(
                    card,
                    &next.public.players[id],
                    &next.card_set,
                )
            });
        if grants_dwelling_plan {
            let default = crate::pending::PendingResolution::Renovate {
                confirmed: can_renovate_with_cost(
                    &next.public.players[id],
                    crate::cards::RenovateCost::Normal,
                    None,
                ),
            };
            crate::on_play_real_actions::finish_dwelling_plan(
                &mut next,
                id,
                construction.take().unwrap_or(&default),
            )?;
        } else if matches!(
            construction,
            Some(
                crate::pending::PendingResolution::Renovate { .. }
                    | crate::pending::PendingResolution::RenovateWithWood
            )
        ) {
            return Err("this work action did not grant the Dwelling Plan renovation".into());
        }
        let previous = &self.public.players[id];
        let owner = &next.public.players[id];
        let shelter_sites = next.card_set.definition("A001").and_then(|card| {
            if crate::on_play_real_actions::shelter_work_space(action.space)
                && !previous.played_cards.iter().any(|id| id == "A001")
                && owner.played_cards.iter().any(|id| id == "A001")
            {
                crate::on_play_real_actions::shelter_work_offer(card, owner)
            } else {
                None
            }
        });
        if let Some(sites) = shelter_sites {
            let choice = match construction {
                Some(crate::pending::PendingResolution::BuildStable { site_index }) => {
                    construction = None;
                    *site_index
                }
                // Only headless projections reach here without the person's
                // choice. Their default matches the existing stable policy.
                _ => Some(0),
            };
            crate::on_play_real_actions::finish_shelter(&mut next, id, &sites, choice)?;
        } else if matches!(
            construction,
            Some(crate::pending::PendingResolution::BuildStable { .. })
        ) {
            return Err("this work action did not grant the Shelter stable".into());
        }
        // A preview never chooses a field or seed. It can project a given
        // Furrows choice only when this action produced that exact grant.
        let has_furrows = |p: &Player| p.played_cards.iter().any(|card_id| card_id == "D003");
        let grants_furrows = !has_furrows(&self.public.players[id])
            && has_furrows(&next.public.players[id])
            && next.card_set.definition("D003").is_some_and(|card| {
                crate::on_play_real_actions::can_defer_furrows(card, &next.public.players[id])
            });
        if let Some(planting) = planting {
            if !grants_furrows
                || !crate::on_play_real_actions::furrows_sow_options(&next.public.players[id])
                    .contains(planting)
            {
                return Err("planting is not a legal Furrows choice for this work action".into());
            }
        }
        if grants_furrows {
            crate::on_play_real_actions::finish_furrows(&mut next, id, planting)?;
        }
        // D001 has no preview-supplied choice: project the same deterministic
        // first-candidate default the headless path uses, and pass left, so
        // the discarded preview clone never stalls on the owner's choice.
        let has_d001 = |p: &Player| p.played_cards.iter().any(|card_id| card_id == "D001");
        let grants_d001 = !has_d001(&self.public.players[id])
            && has_d001(&next.public.players[id])
            && next.card_set.definition("D001").is_some_and(|card| {
                crate::on_play_real_actions::can_defer_d001(card, &next.public.players[id])
            });
        if grants_d001 {
            let site =
                crate::pass_left_special_ops::zigzag_plow_candidates(&next.public.players[id])
                    .into_iter()
                    .next();
            crate::on_play_real_actions::finish_d001(&mut next, id, site)?;
        }
        // E004 preview: project the first candidate and pass left so the
        // preview clone never stalls on the owner's field choice.
        let has_e004 = |p: &Player| p.played_cards.iter().any(|card_id| card_id == "E004");
        let grants_e004 = !has_e004(&self.public.players[id])
            && has_e004(&next.public.players[id])
            && next.card_set.definition("E004").is_some_and(|card| {
                crate::on_play_real_actions::can_defer_e004(card, &next.public.players[id])
            });
        if grants_e004 {
            if let Some(site) =
                crate::on_play_real_actions::e004_grain_cells(&next.public.players[id])
                    .into_iter()
                    .next()
            {
                crate::on_play_real_actions::finish_e004(&mut next, id, site)?;
            }
        }
        let fireplace_choice = match construction {
            Some(crate::pending::PendingResolution::ImprovementAction { improvement_index }) => {
                construction = None;
                Some(*improvement_index)
            }
            _ => None,
        };
        let site_manager_choice = match construction {
            Some(crate::pending::PendingResolution::SiteManagerPurchase {
                option_index,
                baking,
            }) => {
                construction = None;
                Some((*option_index, baking.as_slice()))
            }
            _ => None,
        };
        let (transition, _) = next.apply_post_work_card_effects(
            id,
            action,
            &self.public.players[id],
            PostWorkMode::HarvestPreview {
                fireplace_choice,
                site_manager_choice,
                paid_plow,
            },
            &self.public.accumulations,
            &self.public.animal_accumulations,
        )?;
        // The discarded projection must expose the same milestone reward before feeding.
        crate::a144_milestone::settle(&mut next, &a144_before);
        // PR #392 headless contract inside the read-only preview: a decision
        // with a deterministic, legal default (the A-deck after_worker_space
        // cards) is resolved with that default on the discarded clone, so the
        // UI preview stays usable for games that play those cards. A decision
        // that genuinely needs a player choice keeps the precise error: the
        // preview never guesses a player's choice. The pending hash is stamped
        // here because the preview commits nothing — the same stamp
        // `commit_pause_decision` writes on the committed path.
        let mut transition = transition;
        while let Transition::Paused(ref pending) = transition {
            let choice = if pending.player == id
                && worker_plow.is_some_and(|(requested, _)| {
                    OwnerPlowSource::offer(pending).is_some_and(|(source, _)| source == requested)
                }) {
                worker_plow
                    .take()
                    .map(|(_, sites)| crate::pending::PendingResolution::PlowFields {
                        site_indices: sites.to_vec(),
                    })
            } else if matches!(pending.kind, crate::pending::PendingKind::BuildRooms { .. })
                || (pending.player == id
                    && pending.b166_purchase().is_some()
                    && matches!(
                        construction,
                        Some(crate::pending::PendingResolution::Custom { .. })
                    ))
            {
                construction.take().cloned()
            } else {
                None
            };
            let Some(resolution) = choice.or_else(|| {
                crate::paper_knife::cpu_child_default(pending)
                    .or_else(|| pending.kind.default_resolution())
            }) else {
                return Err("preview cannot handle paused decision".into());
            };
            let hash = next.state_hash();
            if let Some(pending) = next.pending.as_mut() {
                pending.state_hash_before = hash;
            }
            transition = if pending.is_a149_room_offer() {
                next.preview_pending_room_event(resolution)?
            } else {
                next.resolve_pending_and_resume(resolution)?
            };
        }
        if construction.is_some() {
            return Err("this work action did not offer the requested construction".into());
        }
        if worker_plow.is_some() {
            return Err("this work action did not offer the requested plow choice".into());
        }
        // Commit the placement (board space or card action space).
        let typed_commit = next.commit_typed_card_action(id, action, &self.public.players[id])?;
        if !typed_commit {
            if let Detail::UseCardActionSpace { card_id } = &action.detail {
                next.commit_card_action_space_placement(id, card_id);
            } else {
                // A025 Bassinet: same shared logic as in apply_with_plans_impl.
                next.consume_bassinet_share(id, action.space);
                next.consume_c150_share(id, action.space);
                next.commit_work_action(id, action)?;
                next.record_work_phase_commit(id, action.space, &self.public.players[id]);
            }
        }
        crate::a144_milestone::settle(&mut next, &a144_before);
        Ok(next)
    }

    /// Project fields and optional feeding after the final work action on a
    /// disposable game. Staged final-worker decisions use the same boundary.
    pub(crate) fn project_harvest_after_final_work(
        mut self,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState> {
        self.prepare_pre_harvest()?;
        self.project_harvest_after_preparation(feeding)
    }

    pub(crate) fn project_harvest_after_preparation(
        mut self,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState> {
        if let Some(plans) = feeding {
            self.project_prepared_harvest_feeding(plans)?;
        } else {
            self.harvest_fields()?;
        }
        Ok(self.public)
    }
}

pub(super) fn selected_round_space_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    current: u8,
    rounds: &[u8],
) -> Result<crate::cards::CardSet> {
    use crate::cards::{CardEffect, RoundSpaceTargets};
    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        // E139 ウサギ飼い (Bunny Breeder): the food amount is the chosen
        // round's offset from the current round, so materialize the
        // placement here (payload amount = `target - current`) instead of
        // converting a `Choose*` target set. In round 14 no future round
        // exists, so an empty selection converts to an empty placement.
        if let CardEffect::OnPlayPlaceFoodOnChosenFutureRound = effect {
            let amount = match rounds {
                [] if current >= 14 => 0,
                [round] if *round > current && *round <= 14 => u32::from(*round - current),
                _ => return Err("invalid E139 future-round selection".into()),
            };
            *effect = CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Absolute(rounds.to_vec()),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount,
                }],
                action: None,
                from_supply: false,
            };
            selections += 1;
            continue;
        }
        if let CardEffect::OnPlayPlaceOnRoundSpaces { targets, .. } = effect {
            if matches!(
                targets,
                RoundSpaceTargets::ChooseOffsets { .. }
                    | RoundSpaceTargets::ChooseConsecutive { .. }
                    | RoundSpaceTargets::ChooseFutureOdd { .. }
            ) {
                targets.validate_selection(current, rounds)?;
                *targets = RoundSpaceTargets::Absolute(rounds.to_vec());
                selections += 1;
            }
        }
    }
    if selections != 1 {
        return Err("card must have exactly one round-space selection".into());
    }
    Ok(temporary)
}

pub(super) fn selected_round_space_order_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    first_payload: crate::model::RoundSpacePayload,
) -> Result<crate::cards::CardSet> {
    use crate::cards::CardEffect;

    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        if let CardEffect::OnPlayPlaceAlternatingPayloads {
            rounds,
            first,
            second,
        } = effect
        {
            if first_payload != *first && first_payload != *second {
                return Err("selected round-space payload is not an option".into());
            }
            let (start, alternate) = if first_payload == *first {
                (*first, *second)
            } else {
                (*second, *first)
            };
            let payloads = (0..*rounds)
                .map(|index| if index % 2 == 0 { start } else { alternate })
                .collect();
            *effect = CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: crate::cards::RoundSpaceTargets::Offsets((1..=*rounds).collect()),
                payloads,
                action: None,
                from_supply: false,
            };
            selections += 1;
        }
    }
    if selections != 1 {
        return Err("card must have exactly one alternating round-space choice".into());
    }
    Ok(temporary)
}

/// B065 小麦貯蔵庫 (Grain Depot): materialize the paid-material-dependent
/// placement for one `PlayMinorChoice` option. The paid good is read from the
/// card's paired `OnPlayPayAlternativeCost` option, then the
/// `OnPlayPlaceGrainByPaidMaterial` metadata becomes a concrete
/// `OnPlayPlaceOnRoundSpaces` (`RoundSpaceTargets::NextN`) carrying 1 grain
/// per target round. The caller re-dispatches the same `PlayMinorChoice`
/// detail against the temporary set, so cost validation/payment and the
/// round-start collection (`StartRoundCollectOwnRoundSpace`) run through the
/// ordinary paths; the converted definition no longer carries the metadata,
/// so the recursive entry does not re-materialize.
pub(super) fn selected_paid_material_round_space_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    option: usize,
) -> Result<crate::cards::CardSet> {
    use crate::cards::CardEffect;

    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    // The paid good is the first entry of the chosen alternative-cost
    // branch (B065's branches are single-good: 2 wood / 2 clay / 2 stone).
    let paid_good = card.effects.iter().find_map(|effect| match effect {
        CardEffect::OnPlayPayAlternativeCost { options } => options
            .get(option)
            .and_then(|branch| branch.first().map(|&(good, _)| good)),
        _ => None,
    });
    let paid_good = paid_good.ok_or("card does not offer a paid-material alternative cost")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        if let CardEffect::OnPlayPlaceGrainByPaidMaterial {
            rounds_by_paid_good,
        } = effect
        {
            let rounds = rounds_by_paid_good
                .iter()
                .find(|&&(good, _)| good == paid_good)
                .map(|&(_, rounds)| rounds)
                .ok_or("paid material has no round-space mapping")?;
            *effect = CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: crate::cards::RoundSpaceTargets::NextN(rounds),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Grain,
                    amount: 1,
                }],
                action: None,
                from_supply: false,
            };
            selections += 1;
        }
    }
    if selections != 1 {
        return Err("card must have exactly one paid-material round-space placement".into());
    }
    Ok(temporary)
}

pub(super) fn require_none(d: &Detail) -> Result<()> {
    if !matches!(d, Detail::None) {
        Err("unexpected detail".into())
    } else {
        Ok(())
    }
}
pub(crate) fn may_plow_two(p: &Player, defs: &[crate::cards::CardDefinition]) -> bool {
    use crate::cards::{CardEffect, PassiveRule};
    p.played_cards.iter().any(|id| {
        defs.iter().find(|def| &def.id == id).is_some_and(|def| {
            def.effects.contains(&CardEffect::Passive {
                rule: PassiveRule::OrderedPlowPair,
            })
        })
    })
}

pub(crate) fn skimmer_plow_pairs(p: &Player) -> impl Iterator<Item = [usize; 2]> + '_ {
    (0..FARM_CELLS)
        .filter_map(|first| {
            let mut after = p.clone();
            plow(&mut after, first).ok().map(|()| (first, after))
        })
        .flat_map(|(first, after)| {
            (0..FARM_CELLS).filter_map(move |second| {
                plow(&mut after.clone(), second)
                    .ok()
                    .map(|()| [first, second])
            })
        })
}

pub(super) fn plow(p: &mut Player, i: usize) -> Result<()> {
    plow_at(p, i, true)
}

/// Place one field tile on cell `i`. `adjacent` keeps the Farmland
/// action's adjacency rule (a new field must touch an existing one once the
/// player has any); `false` allows a detached field, which C017 新しい畑
/// (Newly-Plowed Field) prints ("it need not be adjacent to another field").
pub(crate) fn plow_at(p: &mut Player, i: usize, adjacent: bool) -> Result<()> {
    if i >= FARM_CELLS || !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return Err("field needs empty tile".into());
    }
    if adjacent
        && p.farm_fields() > 0
        && !neighbors(i)
            .iter()
            .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
    {
        return Err("field must touch existing field".into());
    }
    if crate::cards::future_site_locked(p, i) {
        return Err("future building site locks this space".into());
    }
    // C037 Dwelling Mound: the owner must be able to pay the per-tile food
    // cost before the tile is placed; an unaffordable placement is refused.
    p.pay_field_tile_food_cost()?;
    p.farm[i].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    take_clay_from_cells(p, &[i]);
    Ok(())
}

/// Deterministic on-play field placement for `CardEffect::OnPlayPlowField`
/// (A002 移動耕作 / B068 マメ畑 / C017 新しい畑). Cells are scanned in index
/// order and the first legal one is used: empty, no stable, and — unless
/// `adjacent` is false — adjacent to an existing field whenever the
/// player already has one (the same placement vocabulary the Farmland action
/// uses). `vegetable_only` records the placed field in
/// `Player::vegetable_only_fields` (B068 マメ畑: the card becomes a field
/// where only vegetables can be planted). The play executor cannot represent
/// a play-time pause (the same constraint `auto_animal_plan` works around),
/// so the cell choice is derived from the board instead of asked for; if no
/// legal cell remains before all `fields` are placed, the whole operation
/// fails with `Err("no empty cell available for plowing")`: fields already
/// placed stand (partial placement — the caller owns transaction/rollback,
/// and the play path aborts the play on error).
/// Returns the number of fields actually placed (equals `fields` on `Ok`).
pub fn auto_plow_fields(
    p: &mut Player,
    fields: u32,
    adjacent: bool,
    vegetable_only: bool,
) -> Result<u32> {
    let mut placed = 0;
    for _ in 0..fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            matches!(p.farm[i].tile, Tile::Empty)
                && !p.farm[i].stable
                && (!adjacent
                    || p.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. })))
        }) else {
            return Err("no empty cell available for plowing".into());
        };
        plow_at(p, cell, adjacent)?;
        if vegetable_only {
            p.vegetable_only_fields.insert(cell);
        }
        placed += 1;
    }
    Ok(placed)
}

/// Up-to variant of [`auto_plow_fields`] for 「畑2つまで耕せる」-style
/// effects (A020) and the action-less round-start field deliveries
/// (B018, `RoundSpacePayload::FieldTile`): places fields in farm
/// order while legal cells remain and stops early instead of failing
/// when the farm cannot take all `fields`. The printed cards are
/// permissive (置ける / 耕せる), so a full farm simply places fewer
/// fields. Planning runs on a copy first: a candidate cell that
/// [`plow_at`] rejects (e.g. a future building site lock) is skipped
/// rather than aborting the placement, and the planned cells are then
/// applied to the real player in the same deterministic farm order.
/// Never marks vegetable-only fields (A020 has no such printed
/// restriction). Returns the number of fields actually placed.
pub fn auto_plow_up_to_fields(p: &mut Player, fields: u32, adjacent: bool) -> Result<u32> {
    Ok(place_auto_fields(p, fields, adjacent)?.len() as u32)
}

pub(crate) fn place_auto_fields(p: &mut Player, fields: u32, adjacent: bool) -> Result<Vec<usize>> {
    let mut preview = p.clone();
    let mut planned_cells = Vec::new();
    let mut excluded = [false; FARM_CELLS];
    while (planned_cells.len() as u32) < fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            !excluded[i]
                && matches!(preview.farm[i].tile, Tile::Empty)
                && !preview.farm[i].stable
                && (!adjacent
                    || preview.farm_fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(preview.farm[j].tile, Tile::Field { .. })))
        }) else {
            break;
        };
        if plow_at(&mut preview, cell, adjacent).is_ok() {
            planned_cells.push(cell);
        } else {
            excluded[cell] = true;
        }
    }
    for cell in &planned_cells {
        plow_at(p, *cell, adjacent)?;
    }
    Ok(planned_cells)
}

fn field_doctor_allows(p: &Player) -> bool {
    if !p.played_cards.iter().any(|id| id == "E092")
        || p.family >= 5
        || crate::persistent_effects::is_action_prohibited(
            p,
            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
        )
    {
        return false;
    }
    // Rooms 0 and 5 border 1, 6 and 10. Cell 11 closes the corner.
    let surrounded = [1, 6, 10, 11]
        .iter()
        .all(|&cell| matches!(p.farm[cell].tile, Tile::Field { .. }));
    crate::housing_family_exceptions_ops::E092FieldDoctorState::new()
        .try_use_family_growth_without_room(p.rooms() as u32, surrounded)
        .is_ok()
}

/// The printed animal prerequisite for E151.  Animal holdings on cards and
/// pets count as animals owned by the player, just as they do for the other
/// animal-count rules in the model.
fn delivery_nurse_allows(p: &Player) -> bool {
    p.played_cards.iter().any(|id| id == "E151")
        && p.family < 5
        && !crate::persistent_effects::is_action_prohibited(
            p,
            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
        )
        && [
            crate::model::Animal::Sheep,
            crate::model::Animal::Boar,
            crate::model::Animal::Cattle,
        ]
        .into_iter()
        .all(|kind| p.animal_count(kind) > 0)
}

pub(super) fn grow(p: &mut Player, room_only: bool, round: u8) -> Result<()> {
    grow_with_extra_capacity(p, room_only, round, 0)
}

/// `grow` with game-level residence slots that the player-only capacity
/// cannot see (D085's live occupation-count slot, computed by
/// `Game::d085_residence_slots` from the card definitions and the game's
/// draft-variant mode). `extra_residence_slots` counts toward person
/// capacity for the room check only; it never changes `Player::rooms()`.
pub(super) fn grow_with_extra_capacity(
    p: &mut Player,
    room_only: bool,
    round: u8,
    extra_residence_slots: usize,
) -> Result<()> {
    if p.family >= 5
        || crate::persistent_effects::is_action_prohibited(
            p,
            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
        )
        || (room_only
            && crate::persistent_effects::effective_housing_capacity(p, round)
                + extra_residence_slots
                <= p.family as usize
            && !field_doctor_allows(p))
    {
        return Err("family growth not permitted".into());
    }
    p.family += 1;
    p.newborns += 1;
    Ok(())
}
pub fn sow(p: &mut Player, assignments: &[Plant]) -> Result<()> {
    let mut visited = BTreeSet::new();
    let mut card_field_visited = BTreeSet::new();
    for a in assignments {
        if a.cell < FARM_CELLS && matches!(p.farm[a.cell].tile, Tile::Pasture { .. }) {
            use crate::card_field::{
                register_card_field, sow_card_field, CardFieldCrop, CardFieldSpec,
            };

            let pasture = p
                .pastures
                .iter()
                .find(|pasture| pasture.cells.contains(&a.cell))
                .filter(|pasture| p.can_sow_b072(pasture))
                .ok_or("invalid B072 pasture")?;
            let key = format!("B072-pasture-{}", pasture.id);
            let first = p.b072_field(pasture).is_none();
            if first {
                register_card_field(p, CardFieldSpec::standard(&key))?;
            }
            let crop = match a.crop {
                Crop::Grain => CardFieldCrop::Grain,
                Crop::Vegetable => CardFieldCrop::Vegetable,
            };
            if let Err(err) = sow_card_field(p, &key, 0, crop, a.extra) {
                if first {
                    p.card_fields.pop();
                }
                return Err(err);
            }
            continue;
        }
        // E072 アーティチョーク畑: cells at or above `CARD_FIELD_CELL_BASE`
        // address a slot of a played card's virtual field (`card_as_field`,
        // `data/bga-card-specs/E072.json`). The card field sows exactly like a
        // normal field — pay 1 seed from the supply, place the standard stack
        // (3 grain / 2 vegetables) — through the shared `card_field` stack
        // rules, including the B115 extra crop.
        if let Some((field_index, slot)) = parse_card_field_sow_cell(a.cell) {
            let slot = if a.is_wood() {
                slot - WOOD_SLOT
            } else if a.is_stone() {
                slot - STONE_SLOT
            } else {
                slot
            };
            if !card_field_visited.insert((field_index, slot)) {
                return Err("invalid empty field".into());
            }
            // E080 石の庭: stone plantings decode to `Good::Stone` here (the
            // vegetable `Crop` is only the internal stack-rule carrier,
            // mirroring wood's grain carrier); `sow_card_field` then
            // rejects every non-stone crop on the stone-only field.
            let good = if a.is_stone() {
                if a.crop != Crop::Vegetable {
                    return Err("invalid stone planting".into());
                }
                Good::Stone
            } else {
                match a.crop {
                    Crop::Grain if a.is_wood() => Good::Wood,
                    Crop::Vegetable if a.is_wood() => return Err("invalid wood planting".into()),
                    Crop::Grain => Good::Grain,
                    Crop::Vegetable => Good::Vegetable,
                }
            };
            let crop = crate::card_field::CardFieldCrop::from_good(good)
                .ok_or("crop is not plantable on a card field")?;
            let card_id = p
                .card_fields
                .get(field_index)
                .ok_or("card field index out of range")?
                .spec
                .card_id
                .clone();
            crate::card_field::sow_card_field(p, &card_id, slot, crop, a.extra)?;
            continue;
        }
        if a.cell >= FARM_CELLS
            || !visited.insert(a.cell)
            || !matches!(
                p.farm[a.cell].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            )
        {
            return Err("invalid empty field".into());
        }
        // B068 マメ畑 (Beanfield): the field the card becomes accepts only
        // vegetables, so grain is rejected here — the same choke point the
        // GrainUtilization / Cultivation sow actions go through.
        if a.crop == Crop::Grain && p.vegetable_only_fields.contains(&a.cell) {
            return Err("only vegetables may be planted on this field".into());
        }
        let good = match a.crop {
            Crop::Grain => Good::Grain,
            Crop::Vegetable => Good::Vegetable,
        };
        // B115 板金工の親方: the player MAY place 1 additional crop of the sown type
        // on each field. The choice is per field (a.extra).
        let extra = if a.extra && p.extra_sow_crop_per_field > 0 {
            1
        } else {
            0
        };
        p.supply.pay(good, 1 + extra)?;
        p.farm[a.cell].tile = Tile::Field {
            crop: Some(a.crop),
            remaining: crate::field_sow_occ_ops::sow_yield_per_field(
                a.crop,
                extra,
                p.sow_yield_delta,
            ),
        };
    }
    Ok(())
}

#[cfg(test)]
mod advanced_fencing_and_baking_tests;

impl Game {
    /// Resolve species-specific round-end extra breeding rules (A165 pattern).
    pub fn resolve_round_end_extra_breeds(
        &mut self,
        player_id: usize,
        is_harvest_round: bool,
    ) -> Result<Vec<crate::card_special_ops::ExtraBreedOutcome>> {
        let round = self.public.round;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::resolve_round_end_extra_breeds(
            player,
            round,
            is_harvest_round,
            &BTreeMap::new(),
        )
    }

    /// A165 猪飼い (Pig Breeder): resolve the species-specific round-end extra
    /// breeding foundation (`crate::card_special_ops`) for every owner whose
    /// played cards include A165. The rule registers idempotently, so the
    /// once-per-game breed fires exactly once at the end of round 12 even when
    /// this boundary reruns after a pending decision resumes. The foundation's
    /// housing order is deterministic (same-species pasture -> empty pasture ->
    /// unfenced stable -> pet), so no player decision is involved.
    pub(crate) fn resolve_round_end_extra_breeds_for_owners(&mut self) -> Result<()> {
        if self.card_set.definition("A165").is_none() {
            return Ok(());
        }
        let is_harvest_round = HARVEST_ROUNDS.contains(&self.public.round);
        let owners: Vec<usize> = self
            .public
            .players
            .iter()
            .enumerate()
            .filter(|(_, player)| player.played_cards.iter().any(|id| id == "A165"))
            .map(|(id, _)| id)
            .collect();
        for player_id in owners {
            crate::card_special_ops::register_round_end_extra_breed_rule(
                &mut self.public.players[player_id],
                crate::card_special_ops::RoundEndExtraBreedRule::pig_breeder_a165(),
            );
            self.resolve_round_end_extra_breeds(player_id, is_harvest_round)?;
        }
        Ok(())
    }

    /// Resolve tiered decline-improvement grants (B103 pattern).
    pub fn apply_decline_improvement_grants(
        &mut self,
        player_id: usize,
        choice: &crate::card_special_ops::DeclineImprovementChoice,
    ) -> Result<crate::card_special_ops::DeclineImprovementOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::apply_decline_improvement_grants(player, choice)
    }

    /// Pay an occupation food fee using accumulated space food + supply (B155 pattern).
    pub fn pay_occupation_cost_with_accumulated_space(
        &mut self,
        player_id: usize,
        fee: u32,
        preferred_from_space: Option<u32>,
    ) -> Result<crate::card_special_ops::OccupationSpacePaymentPlan> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::pay_occupation_cost_with_space(
            player,
            &mut self.public.accumulations,
            fee,
            preferred_from_space,
        )
    }

    /// Pay an improvement cost using fixed-ratio substitutions (D117 pattern).
    pub fn pay_improvement_cost_with_fixed_ratio(
        &mut self,
        player_id: usize,
        target: crate::card_special_ops::ImprovementCostTarget,
        base_costs: &BTreeMap<Good, u32>,
        requested_substitutions: Option<&[(String, u32)]>,
    ) -> Result<crate::card_special_ops::FixedRatioSubstitutionPlan> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::pay_fixed_ratio_improvement_cost(
            player,
            target,
            base_costs,
            requested_substitutions,
        )
    }

    /// Apply post-space distinct building-resource exchanges (E082 pattern).
    pub fn apply_post_space_building_exchanges(
        &mut self,
        player_id: usize,
        space: Space,
        choices: &[crate::card_special_ops::BuildingResourceExchangeChoice],
    ) -> Result<Vec<crate::card_special_ops::BuildingResourceExchangeChoice>> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::card_special_ops::apply_post_space_building_resource_exchanges(
            player, space, choices,
        )
    }
}

#[cfg(test)]
mod stable_building_rule_tests;

#[cfg(test)]
mod m6_passive_engine_tests;

/// Boundary tests for the B013/B126 room-cost ruling (2026-11-20 static
/// review #386/#387, implementation-side card): both cards are a FIXED
/// REPLACEMENT of the room material count — B013 makes wooden rooms cost
/// exactly 2 wood + 2 reeds, B126 makes a room cost exactly 3 of the current
/// house material + 2 reeds — never a discount of the base value. The tests
/// pin the payment at two different base room costs (2 wood / 3 wood), the
/// clay-room exclusion for B013, the payer (owner's own supply), the card
/// destination (played area, passive persists) and the firing point (from
/// play onward, not before).
#[cfg(test)]
mod b013_b126_room_cost_replacement_tests;

#[cfg(test)]
mod m6_extra_passive_engine_tests;

#[cfg(test)]
mod grow_with_minor_regression_tests;
// B010 移動住宅 (Caravan) scenario tests through real two-player games: the
// printed 3 wood + 3 food cost (exact payment or atomic rejection), the
// owner-only housing scope and its one-person capacity boundary, and the
// growth check that runs before the card play so only an already-played
// B010 supplies the extra housing.
#[cfg(test)]
mod b010_caravan_scenario_tests;
#[cfg(test)]
mod m6_bake_detection_tests;

#[cfg(test)]
mod audit_p2_1_exhaustive_tests;

#[cfg(test)]
mod plow_up_to_tests;

#[cfg(test)]
mod p1_tests {
    include!("p1_tests.rs");
}

#[cfg(test)]
pub(crate) mod renovation_followup_tests {
    include!("renovation_followup_tests.rs");
}

/// 2026-11-20 static review boundary tests (#386/#387 triage, implementation
/// card 3/4): B095 (Master Bricklayer). The official text discounts the stone
/// cost of MAJOR improvements by the number of rooms built FROM the initial
/// house, so the initial 2-room wooden house never counts. Boundaries 0/1/3
/// built rooms must move the Well's stone cost 3 -> 2 -> 0 (saturated); the
/// discount must not apply without the card, must not leak into renovations,
/// and a real purchase must pay the discounted stone from the owner's own
/// supply while the improvement lands in the owner's improvements.
#[cfg(test)]
mod b095_major_stone_discount_boundary_tests;

// Construction-discount (discount_cost) can/cannot-discount boundary tests
// across room/stable/improvement/renovation costs (issue #2650).
#[cfg(test)]
mod discount_cost_boundary_tests;

#[cfg(test)]
mod a017_market_detail_tests;
#[cfg(test)]
mod explicit_cost_substitution_tests;
// D126 畑の耕作者 card-stack tests through the real engine paths. Lives as an
// in-src test module (the `tests/` integration tree is a protected path this
// change may not touch); `cargo nextest` runs it with the rest of the lib
// tests. Port of PR #825's `tests/d126_field_cultivator.rs`.
#[cfg(test)]
mod d126_field_cultivator_tests;

// D127 稼ぎ頭 (Hardworking Man) regression tests through the real engine
// paths: the C128 round-based room cost, the B067 before-bake gain ordering
// and the E144 wares-salesman trigger. In-src module (the `tests/` tree is a
// protected path for this change).
#[cfg(test)]
mod d127_hardworking_man_tests;

// A065 Seed Pellets scenario coverage must stay in src/ because the external
// tests/ tree is protected for this task.
#[cfg(test)]
mod a065_scenario_tests;

// A088 生け垣管理人 (Hedge Keeper) scenario coverage through real two-player
// games: play through the occupation action, then fence. Also lives in src/
// because the external tests/ tree is protected for this task.
#[cfg(test)]
mod a088_hedge_keeper_scenario_tests;

pub(crate) fn action_accommodated_all_accumulated_animals(action: &Action) -> bool {
    matches!(
        action.space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    ) && matches!(
        &action.detail,
        Detail::Animals(plan)
            if plan.cook == 0
                && plan.discard == 0
                && (plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
                    + plan.to_stables.len() as u32
                    + plan.to_cards.iter().map(|x| x.quantity).sum::<u32>()
                    + u32::from(plan.pet))
                    > 0
    )
}

#[test]
fn b072_pasture_sowing_capacity_and_harvest() {
    let mut p = Player::new(0, 0);
    for (id, cells) in [(0, vec![1usize]), (1, vec![2, 3]), (2, vec![6, 7, 8])] {
        for &cell in &cells {
            p.farm[cell].tile = Tile::Pasture { id };
        }
        p.pastures.push(Pasture {
            id,
            cells,
            animal: None,
            quantity: 0,
        });
    }
    let grain = |cell| Plant {
        cell,
        crop: Crop::Grain,
        extra: false,
    };
    p.supply.grain = 2;
    assert!(!can_sow(&p));
    assert!(sow(&mut p, &[grain(1)]).is_err());
    p.played_cards.push("B072".into());
    assert!(can_sow(&p));
    assert_eq!(p.fields(), 0);
    assert_eq!(p.pasture_capacity(&p.pastures[1]), 4);
    assert!(sow(&mut p, &[grain(6)]).is_err());
    sow(&mut p, &[grain(3)]).unwrap();
    assert!(sow(&mut p, &[grain(2)]).is_err());
    assert_eq!(p.pasture_capacity(&p.pastures[0]), 2);
    p.supply.grain = 0;
    assert!(sow(&mut p, &[grain(1)]).is_err());
    assert_eq!(p.fields(), 1);
    p.supply.grain = 1;
    sow(&mut p, &[grain(1)]).unwrap();
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.fields(), 2);
    assert_eq!(p.pastures.len(), 3);
    assert_eq!(p.pasture_capacity(&p.pastures[0]), 1);
    assert_eq!(p.pasture_capacity(&p.pastures[1]), 2);
    assert_eq!(p.pasture_capacity(&p.pastures[2]), 6);
    for _ in 0..3 {
        crate::card_field::harvest_card_fields(&mut p);
    }
    assert_eq!(p.supply.grain, 6);
    sow(&mut p, &[grain(2)]).unwrap();
    assert_eq!(p.fields(), 2);
    assert_eq!(p.pasture_capacity(&p.pastures[1]), 2);
}

#[cfg(test)]
pub(crate) mod action_grant_tests {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, RoundCard, Space};

    // Draft the card into seat zero and start with Major Improvement available.
    // Keep the initial state reproducible by the normal save loader.
    pub fn draft(id: &str, players: usize) -> Game {
        let set = card_set_for_game(players, true);
        let mut hands = vec![Vec::new(); players];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut ids = set
                .definitions
                .iter()
                .filter(|d| d.kind == kind)
                .map(|d| d.id.clone())
                .collect::<Vec<_>>();
            if let Some(index) = ids.iter().position(|v| v == id) {
                ids.swap(0, index);
            }
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend_from_slice(&ids[seat * 7..seat * 7 + 7]);
            }
        }
        let seed = (0..100)
            .find(|&seed| {
                Game::new(Config {
                    players,
                    seed,
                    ..Config::default()
                })
                .public
                .revealed
                    == [RoundCard::MajorImprovement]
            })
            .unwrap();
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    pub fn take(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }

    pub fn replay(mut initial: Game, game: &Game) {
        for i in 0..game.log.events.len() {
            initial
                .apply_recorded_at(&game.log.events, i, game.pending.is_some())
                .unwrap();
        }
        assert_eq!(initial.state_hash(), game.state_hash());
    }

    pub fn roundtrip(initial: Game, game: &Game) {
        let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(loaded.state_hash(), game.state_hash());
        replay(initial, game);
    }
}
