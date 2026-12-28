// D074 王家の木材 (Royal Wood) - per-card definition (Issue #3312).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Spec: data/bga-card-specs/D074.json; contract cases:
// data/bga-card-tests/D074.json. The ledger keeps
// `implementation_status: not_started` for this wave and the spec JSON must
// match the ledger (`scripts/validate_bga_card_specs.py`), so the status flip
// is left to the batch step that owns the ledger CSV.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv row D074,
// read in our own words): a minor improvement costing 1 food. At the end of
// the owner's own work turn in which they used the action space 「農場拡充」
// (Farm Expansion) or built an improvement (major or minor), they gain 1 wood
// per 2 wood paid on those actions, rounded down. The wood is paid in full
// during the action; the card refunds afterwards — never an upfront discount
// (docs/rule-decisions.md §4; the spec's old passive `discount_cost` reading
// was ruled wrong and reverted to `effects = null` fail-closed).
//
// Mechanism: rides the after-worker snapshot dispatch (`EventKind::WorkerPlaced`
// with the engine's pre-action player snapshot — the same trigger family as
// D027 再教育 / A048 削り馬). The condition opens on the owner's OWN work
// turn whose snapshot diff shows either the printed space use or an
// improvement build (a major enters `improvements`, a minor enters
// `played_cards`). Because the dispatch carries no payment detail for a
// Meeting Place improvement play, the handler reconstructs the wood actually
// paid on the qualifying actions from the same snapshot pair through
// `qualifying_wood_paid`: the Farm Expansion room/stable charges mirror the
// canonical construction charging rules (src/engine/construction.rs and the
// Farm Expansion executor in src/engine/work.rs), and improvement builds read
// the discounted payable costs. The rebate itself is the shared tested
// helper `trigger_bonus_ops::apply_d074_royal_wood_turn_end`
// (floor(wood_paid / 2)), whose ratio the definition carries as
// `per: 2, refund: 1`.
//
// Known boundaries (recorded, not guessed): pass-left minors
// (`PostPlayPassLeft`) leave `played_cards` before the after-worker dispatch
// and are not counted; B145 reed-for-wood room payment choices (the
// `ConstructionPayment::Rooms` detail path, unreachable through the plain
// `Detail::Build` the contract cases use), clay tokens picked up mid-build
// and A123's wood-site room detail are not reconstructed from the snapshot;
// B024's second placement of one turn is a second dispatch and therefore a
// second, independent floored rebate (the D027 one-turn-one-dispatch
// model); a turn that only plays D074 itself does not qualify (the
// pre-action snapshot does not yet carry the card — the D027 convention).
//
// Sources: ledger card_text row 579 (docs_url
// https://agricola.cloudfree.jp/?p=2847, last checked 2026-11-09) with the
// spec JSON references (Unofficial Compendium v4.1 confirming the
// post-payment end-of-turn refund, BGA game help confirming D74 Royal Wood
// on the official strong banlist, BGA bug 122782 corroborating the wording),
// cross-checked against the printed text as transcribed in the ledger. The
// official Consul Dirigens rules PDF (Asmodee/LOOK OUT, fetched 2026-12-24)
// contains only the expansion overview and parent-card rules — no individual
// card text — so no official online source spells the refund out; the
// printed card remains the primary official source and the reading follows
// the ledger transcription plus the recorded ruling in
// docs/rule-decisions.md §4.

use std::collections::BTreeMap;

use crate::cards::{
    has_play_cost_expr, payable_costs, raw_card_cost_options, CardDefinition, CardEffect, CardKind,
    CardSet, PostPlayDestination,
};
use crate::field_sow_occ_ops::{resolve_flexible_cost, FlexibleCostScope};
use crate::model::{Good, House, Improvement, Player, Space, Supply};

/// Returns the CardDefinition for D074 王家の木材 (Royal Wood).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "D074".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![CardEffect::AfterTurnWoodPaidRefund {
            // The printed qualifying turns: using 農場拡充 (Farm Expansion)
            // or building an improvement (the handler also opens on the
            // improvement-build snapshot diff when the space differs).
            spaces: vec![Space::FarmExpansion],
            // The printed ratio: 1 wood back per 2 wood paid, rounded down.
            per: 2,
            refund: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

// ---------------------------------------------------------------------
// Structural payment reconstruction (Issue #3312)
// ---------------------------------------------------------------------

/// Wood actually paid on the qualifying actions of one worker placement,
/// reconstructed from the engine's pre-action snapshot (`prev`) and the
/// post-action player (`post`). Total by construction: it never fails and
/// never panics; a path it cannot read reports the wood it can prove.
///
/// Two channels, matching the printed text:
///
/// * Farm Expansion (`space == FarmExpansion`): every room and stable built
///   in this action, mirrored against the canonical charging rules
///   (`construction.rs` `room_build_cost_for_round` / room charge and the
///   `work.rs` Farm Expansion executor, including the A014 bundle
///   reduction, the C128/C088/C056 adjustments, chosen payment
///   substitutions and the A123/D015 fallbacks).
/// * Improvement builds: each major in `post.improvements` missing from
///   `prev` counts its discounted payable wood, and each newly played
///   minor/multi-type card in `played_cards` counts its printed wood cost
///   (discounts from `play_cost::payable_costs`; expression costs from the
///   first expanded option minus `improvement_wood_discount`).
///
/// Documented boundaries (see the file header): pass-left minors, B145
/// reed-for-wood room choices, mid-build clay tokens, the A123 batch
/// preference for clay/stone houses and B024's second placement are not
/// reconstructed.
pub(crate) fn qualifying_wood_paid(
    prev: &Player,
    post: &Player,
    space: Option<Space>,
    round: u8,
    set: &CardSet,
) -> u32 {
    let mut supply = prev.supply.clone();
    let mut wood = 0u32;
    if space == Some(Space::FarmExpansion) {
        let rooms = post.rooms().saturating_sub(prev.rooms());
        let stables = post.occupied_stables().saturating_sub(prev.occupied_stables());
        wood = wood.saturating_add(expansion_rooms_wood(
            prev,
            &mut supply,
            rooms,
            stables,
            round,
        ));
        wood = wood.saturating_add(expansion_stables_wood(prev, &mut supply, stables));
    }
    for &item in &post.improvements {
        if prev.improvements.contains(&item) {
            continue;
        }
        wood = wood.saturating_add(major_build_wood(prev, item));
    }
    for id in &post.played_cards {
        if prev.played_cards.contains(id) {
            continue;
        }
        let Some(def) = set.definition(id) else {
            continue;
        };
        if !matches!(
            def.kind,
            CardKind::MinorImprovement | CardKind::MultiType
        ) {
            continue;
        }
        wood = wood.saturating_add(minor_play_wood(def, prev, round));
    }
    wood
}

/// Deducts a mirrored payment from the running supply. Saturating, so the
/// helper stays total even if a mirrored path over-counts.
fn deduct(supply: &mut Supply, payment: &BTreeMap<Good, u32>) {
    for (&good, &amount) in payment {
        supply.set(good, supply.get(good).saturating_sub(amount));
    }
}

/// Mirror of `construction.rs` `frame_builder_substitution_applies`
/// (A123 梁打ち: 2 clay or 2 stone may be replaced by 1 wood).
fn frame_builder_applies(prev: &Player, material: Good, amount: u32) -> bool {
    prev.frame_builder_substitution && matches!(material, Good::Clay | Good::Stone) && amount >= 2
}

/// The ordinary room charge from `construction_charge_with_a123_preference`
/// with no explicit wood-site choice: direct material + reed payment when
/// no substitution plan is active, otherwise the chosen-plan solver.
fn ordinary_room_payment(
    prev: &Player,
    supply: &Supply,
    material: Good,
    due: u32,
    reed_due: u32,
) -> Option<BTreeMap<Good, u32>> {
    if prev.flexible_cost_substitutions.is_empty() {
        if supply.get(material) >= due && supply.get(Good::Reed) >= reed_due {
            let mut payment = BTreeMap::new();
            if due > 0 {
                payment.insert(material, due);
            }
            if reed_due > 0 {
                payment.insert(Good::Reed, reed_due);
            }
            Some(payment)
        } else {
            None
        }
    } else {
        let costs = BTreeMap::from([(material, due), (Good::Reed, reed_due)]);
        resolve_flexible_cost(
            supply,
            &costs,
            &prev.flexible_cost_substitutions,
            FlexibleCostScope::RoomBuilding,
        )
    }
}

/// Mirror of `construction.rs` `room_build_cost_for_round` (the material due
/// per room before the A014 bundle reduction), kept card-side so this card
/// needs no engine visibility change. Only the wooden-house branch feeds
/// ordinary room wood; the clay/stone branches exist so the A123/D015
/// fallback affordability checks read the same due as the engine.
fn room_material_unit_cost(prev: &Player, round: u8) -> u32 {
    let normal = prev.room_material_cost.unwrap_or(5);
    match prev.house {
        House::Wood => {
            let mut cost = normal.min(prev.wooden_room_cost.unwrap_or(5));
            if prev.played_cards.iter().any(|id| id == "C128") {
                cost = cost.min(match round {
                    1..=5 => 5,
                    6..=7 => 4,
                    _ => 3,
                });
            }
            if prev.played_cards.iter().any(|id| id == "C088") {
                cost = cost.saturating_sub(2);
            }
            cost
        }
        House::Clay => {
            let mut cost = if prev.played_cards.iter().any(|id| id == "D121") {
                normal.min(3)
            } else {
                normal
            };
            if prev.played_cards.iter().any(|id| id == "C122") {
                cost = cost.saturating_sub(2);
            }
            cost
        }
        House::Stone => normal
            .saturating_sub(prev.stone_cost_discount)
            .saturating_sub(prev.stone_room_cost_discount),
    }
}

/// Wood paid for the rooms of one Farm Expansion action, mirroring the
/// `work.rs` executor order: the A014 bundle (when 2+ rooms) first shares
/// its material/reed reduction across the rooms, otherwise each room runs
/// the batch charge (A123 preference included when the planning conditions
/// hold), with D015/A123 fallbacks only after an ordinary failure —
/// exactly the engine's order.
fn expansion_rooms_wood(
    prev: &Player,
    supply: &mut Supply,
    rooms: usize,
    stables: usize,
    round: u8,
) -> u32 {
    if rooms == 0 {
        return 0;
    }
    let material = match prev.house {
        House::Wood => Good::Wood,
        House::Clay => Good::Clay,
        House::Stone => Good::Stone,
    };
    let bundle = rooms >= 2 && prev.played_cards.iter().any(|id| id == "A014");
    let mut material_reduction: u32 = if bundle {
        match prev.house {
            House::Wood => 2,
            House::Clay => 3,
            House::Stone => 4,
        }
    } else {
        0
    };
    let mut reed_reduction: u32 = if bundle { 2 } else { 0 };
    let room_reed =
        crate::persistent_effects::effective_room_reed_cost_for_round(prev, 0, Some(round));
    let reserved_wood = (stables as u32).saturating_mul(2);
    let mut wood = 0u32;
    for idx in 0..rooms {
        let unit = room_material_unit_cost(prev, round);
        let reduction = material_reduction.min(unit);
        material_reduction -= reduction;
        let mut reed_due = room_reed;
        let reed_cut = reed_reduction.min(reed_due);
        reed_due -= reed_cut;
        reed_reduction -= reed_cut;
        let due = unit.saturating_sub(reduction);

        // A123 batch planning (`frame_builder_preferred`): only the ordinary
        // per-room batch path reaches it (never the A014 bundle), and the
        // snapshot carries no Build detail, so wood-site rooms are treated
        // as ordinary sites (documented boundary).
        let remaining_rooms = rooms - idx;
        let prefer_frame_builder = !bundle
            && remaining_rooms > 1
            && frame_builder_applies(prev, material, unit)
            && supply.get(material) < unit.saturating_mul(remaining_rooms as u32)
            && supply.wood.saturating_sub(reserved_wood) >= 1;

        let payment = if prefer_frame_builder
            && supply.get(material) >= due.saturating_sub(2)
            && supply.wood >= 1
            && supply.get(Good::Reed) >= reed_due
        {
            // `frame_builder_charge`: material (due - 2) + 1 wood + reed.
            let mut payment = BTreeMap::new();
            if due > 2 {
                payment.insert(material, due - 2);
            }
            payment.insert(Good::Wood, 1);
            if reed_due > 0 {
                payment.insert(Good::Reed, reed_due);
            }
            Some(payment)
        } else {
            ordinary_room_payment(prev, supply, material, due, reed_due)
        };

        match payment {
            Some(payment) => {
                wood = wood.saturating_add(payment.get(&Good::Wood).copied().unwrap_or(0));
                deduct(supply, &payment);
            }
            None => {
                // Engine fallbacks on ordinary failure, in the engine's
                // order: D015 レンガの柱 first (clay rooms only), then the
                // A123 substitution. Both pay 1 wood.
                if material == Good::Clay
                    && prev.played_cards.iter().any(|id| id == "D015")
                    && supply.get(Good::Clay) >= due.min(2)
                    && supply.wood >= 1
                    && supply.get(Good::Reed) >= reed_due.min(1)
                {
                    supply.set(Good::Clay, supply.get(Good::Clay) - due.min(2));
                    supply.set(Good::Wood, supply.wood - 1);
                    supply.set(
                        Good::Reed,
                        supply.get(Good::Reed).saturating_sub(reed_due.min(1)),
                    );
                    wood += 1;
                } else if frame_builder_applies(prev, material, due)
                    && supply.get(material) >= due.saturating_sub(2)
                    && supply.wood >= 1
                    && supply.get(Good::Reed) >= reed_due
                {
                    if due > 2 {
                        supply.set(material, supply.get(material) - (due - 2));
                    }
                    supply.set(Good::Wood, supply.wood - 1);
                    supply.set(Good::Reed, supply.get(Good::Reed) - reed_due);
                    wood += 1;
                }
                // Otherwise the engine could not have completed this action;
                // nothing provable is counted (total by construction).
            }
        }
    }
    wood
}

/// Wood paid for the stables of one Farm Expansion action, mirroring the
/// `work.rs` executor: C056's first clay stable while wood runs short,
/// otherwise the ordinary 2-wood stable (1 wood from the third stable on
/// with C088), with chosen payment substitutions resolved like
/// `build_stable_with_wood`.
fn expansion_stables_wood(prev: &Player, supply: &mut Supply, stables: usize) -> u32 {
    if stables == 0 {
        return 0;
    }
    let has_c056 = prev.played_cards.iter().any(|id| id == "C056");
    let mut clay_stable_used = false;
    let base_occupied = prev.occupied_stables();
    let mut wood = 0u32;
    for idx in 0..stables {
        let remaining = (stables - idx) as u32;
        // Stables built earlier in this action raise the occupied count
        // exactly once per iteration (no manual loop counter).
        let occupied = base_occupied + idx;
        if has_c056
            && !clay_stable_used
            && supply.get(Good::Clay) >= 1
            && supply.wood < 2 * remaining
        {
            supply.set(Good::Clay, supply.get(Good::Clay) - 1);
            clay_stable_used = true;
        } else {
            let cost = if prev.played_cards.iter().any(|id| id == "C088") && occupied >= 2 {
                1
            } else {
                2
            };
            let paid = if !prev.flexible_cost_substitutions.is_empty() && cost > 0 {
                let costs = BTreeMap::from([(Good::Wood, cost)]);
                match resolve_flexible_cost(
                    supply,
                    &costs,
                    &prev.flexible_cost_substitutions,
                    FlexibleCostScope::StableBuilding,
                ) {
                    Some(payment) => {
                        let paid = payment.get(&Good::Wood).copied().unwrap_or(0);
                        deduct(supply, &payment);
                        paid
                    }
                    None => {
                        // `build_stable_with_wood` falls back to the direct
                        // wood payment when the solver declines.
                        supply.set(Good::Wood, supply.wood.saturating_sub(cost));
                        cost
                    }
                }
            } else {
                supply.set(Good::Wood, supply.wood.saturating_sub(cost));
                cost
            };
            wood = wood.saturating_add(paid);
        }
    }
    wood
}

/// Discounted payable wood of one freshly built major improvement
/// (`payable_major_cost`, falling back to the discounted printed cost when
/// the substitution solver declines — both apply `improvement_wood_discount`).
fn major_build_wood(prev: &Player, item: Improvement) -> u32 {
    let costs = crate::engine::payable_major_cost(prev, item)
        .unwrap_or_else(|| crate::engine::major_cost(prev, item).into_iter().collect());
    costs.get(&Good::Wood).copied().unwrap_or(0)
}

/// Discounted payable wood of one freshly played minor/multi-type card.
/// Expression costs (`PlayCost`) are read from the first expanded option
/// minus `improvement_wood_discount`; everything else goes through the
/// shared `payable_costs` resolver (which applies the same discounts).
fn minor_play_wood(def: &CardDefinition, prev: &Player, round: u8) -> u32 {
    if has_play_cost_expr(def) {
        raw_card_cost_options(def, round)
            .first()
            .map(|option| {
                option
                    .goods
                    .get(&Good::Wood)
                    .copied()
                    .unwrap_or(0)
                    .saturating_sub(prev.improvement_wood_discount)
            })
            .unwrap_or(0)
    } else {
        payable_costs(def, prev, 0, Some(round))
            .and_then(|costs| costs.get(&Good::Wood).copied())
            .unwrap_or(0)
    }
}

/// Unpacks the action detail (through WithCostSubstitution /
/// WithConstructionPayment) into (base, wood_sites).
fn unpack_detail(detail: &crate::engine::Detail) -> (&crate::engine::Detail, Vec<usize>) {
    match detail {
        crate::engine::Detail::WithCostSubstitution { detail, .. } => unpack_detail(detail),
        crate::engine::Detail::WithConstructionPayment { detail, payment } => {
            let sites = match payment {
                crate::engine::ConstructionPayment::Rooms { wood_sites } => wood_sites.clone(),
                _ => Vec::new(),
            };
            let (base, _) = unpack_detail(detail);
            (base, sites)
        }
        other => (other, Vec::new()),
    }
}

fn detail_card_id(detail: &crate::engine::Detail) -> Option<&str> {
    use crate::engine::Detail as D;
    match detail {
        D::WithCostSubstitution { detail, .. } | D::WithConstructionPayment { detail, .. } => {
            detail_card_id(detail)
        }
        D::PlayMinor { card_id }
        | D::PlayMinorCostOption { card_id, .. }
        | D::PlayMinorChoice { card_id, .. }
        | D::PlayMinorWithPlow { card_id, .. }
        | D::PlayMinorWithRoundSpaces { card_id, .. }
        | D::PlayMinorRoundSpaceOrder { card_id, .. }
        | D::GrowWithMinor { card_id } => Some(card_id.as_str()),
        _ => None,
    }
}

fn detail_cost_option(detail: &crate::engine::Detail) -> Option<usize> {
    use crate::engine::Detail as D;
    match detail {
        D::WithCostSubstitution { detail, .. } | D::WithConstructionPayment { detail, .. } => {
            detail_cost_option(detail)
        }
        D::PlayMinorCostOption { cost_option, .. } => Some(*cost_option),
        _ => None,
    }
}

fn detail_build_sites(detail: &crate::engine::Detail) -> (Vec<usize>, Vec<usize>) {
    use crate::engine::Detail as D;
    let (base, _wood_sites) = unpack_detail(detail);
    match base {
        D::Build { rooms, stables } => (rooms.clone(), stables.clone()),
        _ => (Vec::new(), Vec::new()),
    }
}

fn minor_wood_for_detail(
    def: &CardDefinition,
    prev: &Player,
    round: u8,
    detail: &crate::engine::Detail,
) -> u32 {
    if has_play_cost_expr(def) {
        let options = raw_card_cost_options(def, round);
        let idx = detail_cost_option(detail).unwrap_or(0);
        let Some(raw) = options.get(idx) else {
            return minor_play_wood(def, prev, round);
        };
        let mut goods: BTreeMap<Good, u32> = raw.goods.clone();
        if def.kind == CardKind::MinorImprovement || def.kind == CardKind::MultiType {
            let d = prev.improvement_wood_discount;
            if let Some(v) = goods.get_mut(&Good::Wood) {
                *v = v.saturating_sub(d);
            }
        }
        let scope = crate::model::CostSubstitutionScope::ImprovementCost;
        match prev.resolve_cost_with_substitutions(scope, &goods) {
            Some(paid) => paid.get(&Good::Wood).copied().unwrap_or(0),
            None => goods.get(&Good::Wood).copied().unwrap_or(0),
        }
    } else {
        minor_play_wood(def, prev, round)
    }
}

/// Records the canonical D074 receipt for the owner's current turn.
/// Returns (paid, qualifying) for the trigger.
#[allow(clippy::too_many_arguments)] // mirrors the typed receipt parameters
pub(crate) fn record_d074_receipt(
    player: &mut Player,
    set: &CardSet,
    space: Space,
    detail: &crate::engine::Detail,
    prev: &Player,
    post: &Player,
    round: u8,
    enrich: bool,
) -> (u32, bool) {
    if !prev.played_cards.iter().any(|id| id == "D074") {
        return (player.special_ops.d074_wood_paid_this_turn, player.special_ops.d074_qualifying_this_turn);
    }
    let mut paid = 0u32;
    let mut qualifying = false;
    if space == Space::FarmExpansion {
        qualifying = true;
        let (rooms, stables) = detail_build_sites(detail);
        let (_base, wood_sites) = unpack_detail(detail);
        let mut base_wood = qualifying_wood_paid(prev, post, Some(space), round, set);
        let has_wood_site = wood_sites.iter().any(|site| rooms.contains(site));
        if has_wood_site {
            // Recompute room-by-room: wood-site rooms use the B145
            // substitution (1 wood replaces 1-2 reed, reed zeroed in the
            // solver supply so the wood substitute is forced), other
            // rooms use the ordinary charge, stables via the helper.
            let mut recalc = 0u32;
            let unit = room_material_unit_cost(prev, round);
            let material = match prev.house {
                House::Wood => Good::Wood,
                House::Clay => Good::Clay,
                House::Stone => Good::Stone,
            };
            let reed0 =
                crate::persistent_effects::effective_room_reed_cost_for_round(prev, 0, Some(round));
            let mut sup = prev.supply.clone();
            for site in &rooms {
                if wood_sites.contains(site) {
                    let base_costs =
                        BTreeMap::from([(material, unit), (Good::Reed, reed0)]);
                    let mut avail = sup.clone();
                    avail.reed = 0;
                    let mut rules = crate::field_sow_occ_ops::FlexibleCostSubstitutionRule::b145_brushwood_collector();
                    rules.extend(prev.flexible_cost_substitutions.iter().cloned());
                    match resolve_flexible_cost(
                        &avail,
                        &base_costs,
                        &rules,
                        FlexibleCostScope::RoomBuilding,
                    ) {
                        Some(pay) => {
                            recalc = recalc
                                .saturating_add(pay.get(&Good::Wood).copied().unwrap_or(0));
                            deduct(&mut sup, &pay);
                        }
                        None => {
                            recalc = recalc.saturating_add(unit.max(1));
                        }
                    }
                } else if let Some(pay) =
                    ordinary_room_payment(prev, &sup, material, unit, reed0)
                {
                    recalc =
                        recalc.saturating_add(pay.get(&Good::Wood).copied().unwrap_or(0));
                    deduct(&mut sup, &pay);
                }
            }
            let stables_wood = expansion_stables_wood(prev, &mut sup, stables.len());
            base_wood = recalc.saturating_add(stables_wood);
        }
        paid = paid.saturating_add(base_wood);
    }
    // Major builds via snapshot
    let mut has_major = false;
    for &item in &post.improvements {
        if prev.improvements.contains(&item) {
            continue;
        }
        has_major = true;
        paid = paid.saturating_add(major_build_wood(prev, item));
    }
    if has_major {
        qualifying = true;
    }
    // Minor via Detail (covers pass-left) else snapshot
    if let Some(cid) = detail_card_id(detail) {
        if let Some(def) = set.definition(cid) {
            if matches!(def.kind, CardKind::MinorImprovement | CardKind::MultiType) {
                qualifying = true;
                paid = paid.saturating_add(minor_wood_for_detail(def, prev, round, detail));
            }
        }
    } else {
        for id in &post.played_cards {
            if prev.played_cards.contains(id) { continue; }
            let Some(def) = set.definition(id) else { continue; };
            if matches!(def.kind, CardKind::MinorImprovement | CardKind::MultiType) {
                qualifying = true;
                paid = paid.saturating_add(minor_play_wood(def, prev, round));
            }
        }
    }
    if enrich {
        player.special_ops.d074_wood_paid_this_turn = player
            .special_ops
            .d074_wood_paid_this_turn
            .saturating_add(paid);
        if qualifying {
            player.special_ops.d074_qualifying_this_turn = true;
        }
    }
    (player.special_ops.d074_wood_paid_this_turn, player.special_ops.d074_qualifying_this_turn)
}

pub(crate) fn settle_d074(player: &mut Player) -> u32 {
    let paid = player.special_ops.d074_wood_paid_this_turn;
    let qualifying = player.special_ops.d074_qualifying_this_turn;
    player.special_ops.d074_wood_paid_this_turn = 0;
    player.special_ops.d074_qualifying_this_turn = false;
    if !qualifying {
        return 0;
    }
    crate::trigger_bonus_ops::apply_d074_royal_wood_turn_end(true, paid, &mut player.supply)
}

#[cfg(test)]
mod tests {
    use super::{card_definition, qualifying_wood_paid, record_d074_receipt, settle_d074};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, Player, Space};

    const CARD: &str = "D074";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D074.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D074.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d074_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 1, "D074 carries one effect");

        let crate::cards::CardEffect::AfterTurnWoodPaidRefund {
            spaces,
            per,
            refund,
        } = &definition.effects[0]
        else {
            panic!("D074's effect is the turn-end wood rebate");
        };
        assert_eq!(*spaces, vec![Space::FarmExpansion], "農場拡充 only");
        assert_eq!(*per, 2, "the printed ratio is 2 wood paid");
        assert_eq!(*refund, 1, "…for 1 wood back, floored");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D074 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "王家の木材");
        assert_eq!(spec["identity"]["name_en"], "Royal Wood");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "food", "amount": 1 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D074 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        for required in [
            "D074-farm-expansion-refund",
            "D074-improvement-build-refund",
            "D074-odd-wood-no-refund",
            "D074-no-upfront-discount",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    // Issue #3312 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d074_is_collected_exactly_once_and_reaches_the_game_card_sets() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == CARD)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D074 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Food, 1)]);
            assert_eq!(card.points, 0);
        }

        let registry = crate::registry::build_default_registry().expect("default registry");
        assert!(
            registry.get_by_external(CARD).is_some(),
            "D074 must stay catalogued in the default registry"
        );
        // D-deck cards stay out of the verified A/B preset.
        let preset = crate::cards::verified_basic_card_set(2).expect("two-player preset");
        assert!(preset.definition(CARD).is_none());
    }

    // ---------------- fixtures ----------------

    fn inert_pad(id: String, kind: CardKind) -> CardDefinition {
        CardDefinition {
            id,
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    /// A synthetic minor whose printed cost is `wood` wood: the contract's
    /// improvement-build stand-in (a `wood:3` and a `wood:1` option).
    fn wood_minor(id: &str, wood: u32) -> CardDefinition {
        CardDefinition {
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, wood)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    /// A two-player padded game (the d073 harness pattern) whose card set
    /// holds D074 (played in front of seat 0) plus the two costed synthetic
    /// minors in seat 0's hand, padded with inert filler so
    /// `CardSet::validate` and the full engine paths work end to end.
    fn padded_d074_game() -> (Game, usize) {
        let mut definitions = vec![
            card_definition(),
            wood_minor("D074W3", 3),
            wood_minor("D074W1", 1),
        ];
        for i in 0..16 {
            definitions.push(inert_pad(format!("PAD_OCC_{i}"), CardKind::Occupation));
            definitions.push(inert_pad(
                format!("PAD_MIN_{i}"),
                CardKind::MinorImprovement,
            ));
        }
        let mut seat0_hand = vec!["D074W3".to_owned(), "D074W1".to_owned()];
        for i in 0..5 {
            seat0_hand.push(format!("PAD_MIN_{i}"));
        }
        for i in 0..7 {
            seat0_hand.push(format!("PAD_OCC_{i}"));
        }
        let mut seat1_hand: Vec<String> = (5..12).map(|i| format!("PAD_MIN_{i}")).collect();
        seat1_hand.extend((7..14).map(|i| format!("PAD_OCC_{i}")));
        assert_eq!(seat0_hand.len(), 14, "7 occupations + 7 minors");
        assert_eq!(seat1_hand.len(), 14, "7 occupations + 7 minors");
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 74,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            vec![seat0_hand, seat1_hand],
            0,
        )
        .expect("padded D074 game setup");
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].card_points += card_definition().points;
        (game, 0)
    }

    fn farm_expansion(rooms: &[usize], stables: &[usize]) -> Action {
        Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: rooms.to_vec(),
                stables: stables.to_vec(),
            },
        }
    }

    /// A legal room site from the engine's own hints (adjacent to the
    /// starting room at cell 0).
    fn room_site(game: &Game) -> usize {
        game.detail_hints(Space::FarmExpansion)
            .room_cells
            .first()
            .copied()
            .expect("a legal room site")
    }

    /// An empty stable site distinct from `room`.
    fn stable_site(game: &Game, room: usize) -> usize {
        game.detail_hints(Space::FarmExpansion)
            .stable_cells
            .iter()
            .copied()
            .find(|&cell| cell != room)
            .expect("a legal stable site")
    }

    // ---------------- contract behaviour ----------------

    /// Contract `D074-farm-expansion-refund`: 4 wood paid on Farm Expansion
    /// (two stables) refunds floor(4/2) = 2 wood at the end of the turn.
    #[test]
    fn d074_contract_farm_expansion_refund() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 4;
        game.apply(farm_expansion(&[], &[1, 2]))
            .expect("two stables for 4 wood");
        let p = &game.public.players[p0];
        assert_eq!(p.occupied_stables(), 2, "both stables were built");
        assert_eq!(p.supply.wood, 2, "4 paid, floor(4/2) = 2 refunded");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// Contract `D074-improvement-build-refund`: 3 wood paid to build an
    /// improvement (the synthetic 3-wood minor at the Meeting Place)
    /// refunds floor(3/2) = 1 wood.
    #[test]
    fn d074_contract_improvement_build_refund() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 3;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D074W3".to_owned(),
            },
        })
        .expect("the 3-wood minor must be playable");
        let p = &game.public.players[p0];
        assert!(p.played_cards.iter().any(|id| id == "D074W3"));
        assert_eq!(p.supply.wood, 1, "3 paid, floor(3/2) = 1 refunded");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// Contract `D074-odd-wood-no-refund`: 1 wood paid refunds nothing
    /// (floor(1/2) = 0).
    #[test]
    fn d074_contract_odd_wood_no_refund() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D074W1".to_owned(),
            },
        })
        .expect("the 1-wood minor must be playable");
        let p = &game.public.players[p0];
        assert!(p.played_cards.iter().any(|id| id == "D074W1"));
        assert_eq!(p.supply.wood, 0, "1 paid, floor(1/2) = 0 refunded");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// Contract `D074-no-upfront-discount`: 4 wood + 2 reed cannot start the
    /// 5-wood wooden room — D074 refunds after the action, it never
    /// discounts the price. The control half shows the same room building
    /// with 5 wood + 2 reed and the rebate arriving afterwards
    /// (floor(5/2) = 2), i.e. the full price is paid up front.
    #[test]
    fn d074_contract_no_upfront_discount() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 4;
        game.public.players[p0].supply.reed = 2;
        let room = room_site(&game);
        assert!(
            game.apply(farm_expansion(&[room], &[])).is_err(),
            "4 wood must not build the 5-wood room: no upfront discount"
        );
        let p = &game.public.players[p0];
        assert_eq!(p.supply.wood, 4, "a failed action pays nothing");
        assert_eq!(p.rooms(), 2, "no room was built");

        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 5;
        game.public.players[p0].supply.reed = 2;
        let room = room_site(&game);
        game.apply(farm_expansion(&[room], &[]))
            .expect("5 wood + 2 reed build the room");
        let p = &game.public.players[p0];
        assert_eq!(p.rooms(), 3, "the room is built at the full price");
        assert_eq!(p.supply.wood, 2, "5 paid, floor(5/2) = 2 refunded");
        assert_eq!(p.supply.reed, 0, "the reed is paid in full, no reed refund");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// One room (5 wood) plus one stable (2 wood) in the same Farm
    /// Expansion combine into a single floor: floor(7/2) = 3 wood back
    /// (docs/rule-decisions.md §4 複合合算).
    #[test]
    fn d074_combines_room_and_stable_wood_in_one_floor() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 7;
        game.public.players[p0].supply.reed = 2;
        let room = room_site(&game);
        let stable = stable_site(&game, room);
        game.apply(farm_expansion(&[room], &[stable]))
            .expect("room + stable for 7 wood");
        let p = &game.public.players[p0];
        assert_eq!(p.rooms(), 3, "the room was built");
        assert_eq!(p.occupied_stables(), 1, "the stable was built");
        assert_eq!(p.supply.wood, 3, "7 paid, floor(7/2) = 3 refunded");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// A turn without a qualifying action (Day Laborer) pays no rebate.
    #[test]
    fn d074_grants_nothing_without_a_qualifying_action() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 4;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("inert turn");
        assert_eq!(
            game.public.players[p0].supply.wood, 4,
            "no Farm Expansion, no improvement build: no rebate"
        );
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// The refund belongs to the card owner's own turns only: another
    /// player's qualifying Farm Expansion grants D074's owner nothing.
    #[test]
    fn d074_refund_is_owner_only() {
        let (mut game, p0) = padded_d074_game();
        assert_eq!(p0, 0, "seat 0 owns D074");
        game.public.players[0].supply.wood = 0;
        game.public.players[1].supply.wood = 4;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 0's inert turn");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        game.apply(farm_expansion(&[], &[1, 2]))
            .expect("seat 1 builds two stables");
        assert_eq!(
            game.public.players[0].supply.wood, 0,
            "another player's qualifying turn grants the owner nothing"
        );
        assert_eq!(
            game.public.players[1].supply.wood, 0,
            "seat 1 paid 4 wood and owns no D074"
        );
        assert!(game.validate().is_ok(), "state stays valid");
    }

    // ---------------- structural helper ----------------

    /// The improvement channel reads the discounted payable costs from the
    /// pre-action snapshot: a major build counts its printed wood (minus
    /// `improvement_wood_discount`), a newly played minor its printed wood
    /// cost, and plays without wood count nothing.
    #[test]
    fn d074_qualifying_wood_paid_reads_improvement_builds() {
        let set = CardSet {
            definitions: vec![card_definition(), wood_minor("D074W3", 3)],
        };
        let mut prev = Player::new(0, 0);
        prev.supply.wood = 10;
        prev.supply.stone = 4;
        prev.supply.food = 5;

        // Joinery (家具製作所) costs 2 wood + 2 stone.
        let mut post = prev.clone();
        post.improvements.push(Improvement::Joinery);
        assert_eq!(
            qualifying_wood_paid(&prev, &post, None, 1, &set),
            2,
            "the major's payable wood counts"
        );

        // A wood discount (D096 家具職人の村-style) reduces what is paid.
        prev.improvement_wood_discount = 1;
        assert_eq!(
            qualifying_wood_paid(&prev, &post, None, 1, &set),
            1,
            "the count is the paid wood, after discount"
        );
        prev.improvement_wood_discount = 0;

        // A newly played minor counts its printed wood cost.
        let mut post = prev.clone();
        post.played_cards.push("D074W3".to_owned());
        assert_eq!(
            qualifying_wood_paid(&prev, &post, Some(Space::MeetingPlace), 1, &set),
            3,
            "the minor's 3 wood counts"
        );

        // D074 itself costs food, so its own play adds no wood.
        let mut post = prev.clone();
        post.played_cards.push(CARD.to_owned());
        assert_eq!(
            qualifying_wood_paid(&prev, &post, Some(Space::MeetingPlace), 1, &set),
            0,
            "a food-cost play counts no wood"
        );

        // No snapshot diff: nothing was paid on a qualifying action.
        assert_eq!(
            qualifying_wood_paid(&prev, &prev, Some(Space::MeetingPlace), 1, &set),
            0,
            "an unchanged snapshot proves no payment"
        );
    }

    /// The Farm Expansion channel reads room and stable builds from the
    /// snapshot pair (the contract cases drive this through the engine).
    #[test]
    fn d074_qualifying_wood_paid_reads_farm_expansion_builds() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut prev = Player::new(0, 0);
        prev.supply.wood = 12;
        prev.supply.reed = 4;

        // Two stables built the way the engine charges them (2 wood each):
        // the snapshot pair proves 4 wood paid.
        let mut built = prev.clone();
        for cell in [1usize, 2] {
            built.farm[cell].stable = true;
        }
        built.supply.wood = 12 - 4;
        assert_eq!(
            qualifying_wood_paid(&prev, &built, Some(Space::FarmExpansion), 1, &set),
            4,
            "two stables prove 4 wood paid"
        );

        // A non-Farm-Expansion space never reads the room/stable channel.
        assert_eq!(
            qualifying_wood_paid(&prev, &built, Some(Space::Forest), 1, &set),
            0,
            "another space is not a qualifying use"
        );
        // And without room/stable/improvement diffs there is nothing to
        // count even on Farm Expansion.
        assert_eq!(
            qualifying_wood_paid(&prev, &prev, Some(Space::FarmExpansion), 1, &set),
            0,
            "an unchanged snapshot proves no payment"
        );
    }

    fn wood_option_minor(id: &str) -> CardDefinition {
        use crate::cards::{PlayCostAtom, PlayCostExpr};
        CardDefinition {
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![crate::cards::CardEffect::PlayCost {
                expr: PlayCostExpr::OneOf {
                    options: vec![
                        PlayCostExpr::Item {
                            item: PlayCostAtom::Good {
                                good: Good::Food,
                                amount: 2,
                            },
                        },
                        PlayCostExpr::Item {
                            item: PlayCostAtom::Good {
                                good: Good::Wood,
                                amount: 3,
                            },
                        },
                    ],
                },
            }],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    #[test]
    fn d074_receipt_uses_chosen_cost_option() {
        let def = wood_option_minor("D074OPT");
        let set = CardSet {
            definitions: vec![card_definition(), def],
        };
        let mut prev = Player::new(0, 0);
        prev.played_cards.push(CARD.to_owned());
        prev.supply.wood = 5;
        prev.supply.food = 5;
        let mut post = prev.clone();
        post.played_cards.push("D074OPT".to_owned());
        let mut owner = post.clone();
        let detail = Detail::PlayMinorCostOption {
            card_id: "D074OPT".to_owned(),
            cost_option: 1,
        };
        let (paid, qualifying) = record_d074_receipt(
            &mut owner,
            &set,
            Space::MeetingPlace,
            &detail,
            &prev,
            &post,
            1,
            true,
        );
        assert!(qualifying);
        assert_eq!(paid, 3, "chosen 2nd option pays 3 wood");
        let refund = settle_d074(&mut owner);
        assert_eq!(refund, 1);
    }

    #[test]
    fn d074_receipt_counts_pass_left_minor_via_detail() {
        let mut lefty = wood_minor("D074LEFT", 2);
        lefty.post_play = PostPlayDestination::LeftNeighborHand;
        let set = CardSet {
            definitions: vec![card_definition(), lefty],
        };
        let mut prev = Player::new(0, 0);
        prev.played_cards.push(CARD.to_owned());
        prev.supply.wood = 4;
        // Post already passed the card left: not in played_cards.
        let post = prev.clone();
        let mut owner = post.clone();
        let detail = Detail::PlayMinor {
            card_id: "D074LEFT".to_owned(),
        };
        let (paid, qualifying) = record_d074_receipt(
            &mut owner,
            &set,
            Space::MeetingPlace,
            &detail,
            &prev,
            &post,
            1,
            true,
        );
        assert!(qualifying);
        assert_eq!(paid, 2);
    }

    #[test]
    fn d074_receipt_aggregates_same_turn_multiple_payments() {
        let set = CardSet {
            definitions: vec![card_definition(), wood_minor("D074W1", 1)],
        };
        let mut prev = Player::new(0, 0);
        prev.played_cards.push(CARD.to_owned());
        prev.supply.wood = 4;
        let detail = Detail::PlayMinor {
            card_id: "D074W1".to_owned(),
        };
        let post = prev.clone();
        let mut owner = post.clone();
        record_d074_receipt(
            &mut owner,
            &set,
            Space::MeetingPlace,
            &detail,
            &prev,
            &post,
            1,
            true,
        );
        record_d074_receipt(
            &mut owner,
            &set,
            Space::MeetingPlace,
            &detail,
            &prev,
            &post,
            1,
            true,
        );
        assert_eq!(owner.special_ops.d074_wood_paid_this_turn, 2);
        let refund = settle_d074(&mut owner);
        assert_eq!(refund, 1, "floor((1+1)/2) once, not per payment");
    }
}
