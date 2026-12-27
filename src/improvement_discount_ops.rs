//! E130 やり手 (Overachiever) action-scoped improvement cost discount.
//!
//! Printed body (`data/bga-card-base-ledger.csv` row E130 `card_text`, the
//! authoritative transcription): each time the owner uses a 「子供がほしい」
//! action space, they may additionally build or play one improvement, and that
//! improvement's cost is one lower in the material of their choice (「その進歩
//! のコストは選んだ資材において1つ少なくなる」).
//!
//! The engine expresses "one lower in the chosen material" as the pure cost
//! arithmetic below so the offer
//! (`card_events::worker::discounted_improvement_options`), the pending
//! decision (`pending::PendingKind::DiscountedImprovementAction`) and its
//! resolution (`model::pending_resume`) all agree on the same numbers, and so
//! the discount can be unit-tested without a `Game`.
//!
//! The scope of 「選んだ資材」 — every `Good` (building resources plus crops)
//! or building resources only — is not settled by a primary source; see
//! `data/bga-card-specs/E130.json` `review.unresolved_fields`. These helpers
//! therefore accept whichever `Good` the cost bundle contains and never
//! hard-code a resource list.

use crate::model::{Good, Supply};
use std::collections::BTreeMap;

/// Official Appendix §5 defines resources as the four building resources
/// plus grain and vegetables; food and animals are not resources.
fn is_discountable_resource(good: Good) -> bool {
    matches!(
        good,
        Good::Wood | Good::Clay | Good::Reed | Good::Stone | Good::Grain | Good::Vegetable
    )
}

/// Every distinct final bundle `base` reaches by removing `discount` of one
/// good it contains, paired with the good that carries the reduction.
///
/// The reduction saturates: a good whose whole amount is discounted drops out
/// of the bundle (1 reed - 1 = free), and a good that is absent can never be
/// chosen, because the printed reduction is stated *in* a material the
/// improvement costs. Identical bundles produced from different goods (not
/// reachable today, kept for safety) are emitted once.
pub fn discounted_cost_options(
    base: &BTreeMap<Good, u32>,
    discount: u32,
) -> Vec<(Good, BTreeMap<Good, u32>)> {
    let mut out: Vec<(Good, BTreeMap<Good, u32>)> = Vec::new();
    if discount == 0 {
        return out;
    }
    for (&good, &amount) in base {
        if amount == 0 || !is_discountable_resource(good) {
            continue;
        }
        let mut cost = base.clone();
        let left = amount.saturating_sub(discount);
        if left == 0 {
            cost.remove(&good);
        } else {
            cost.insert(good, left);
        }
        if out.iter().any(|(_, existing)| *existing == cost) {
            continue;
        }
        out.push((good, cost));
    }
    out
}

/// Every cost bundle the printed "one lower in the chosen material" produces,
/// in the model's canonical `Good` order.
///
/// A bundle holding no material at all (a free improvement) is offered once,
/// unchanged: the grant is "build or play 1 improvement", and there is no
/// material for the reduction to bite on.
pub fn offered_costs(base: &BTreeMap<Good, u32>, discount: u32) -> Vec<BTreeMap<Good, u32>> {
    if base.is_empty() {
        return vec![base.clone()];
    }
    let discounted: Vec<_> = discounted_cost_options(base, discount)
        .into_iter()
        .map(|(_, cost)| cost)
        .collect();
    if discounted.is_empty() {
        vec![base.clone()]
    } else {
        discounted
    }
}

/// Which material carries the reduction that turned `base` into `offered`.
///
/// `None` means `offered` is not reachable from `base`, so a tampered or stale
/// answer is refused instead of silently discounting something the improvement
/// never costs. `Some(None)` means `base` costs no material, so the printed
/// reduction is vacuous and nothing is credited. `Some(Some(good))` means
/// credit one `good` for the length of the payment.
pub fn discount_material(
    base: &BTreeMap<Good, u32>,
    offered: &BTreeMap<Good, u32>,
    discount: u32,
) -> Option<Option<Good>> {
    if base.is_empty() || discounted_cost_options(base, discount).is_empty() {
        return (offered == base).then_some(None);
    }
    discount_good_for(base, offered, discount).map(Some)
}

/// Normalizes a printed cost list (`(Good, u32)` pairs, zero amounts dropped)
/// into the bundle the discount arithmetic works on. Major improvements report
/// their cost as a list (`engine::major_cost`), minors as a bundle
/// (`cards::card_costs`); both normalize to the same shape here so the offer and
/// the resolution compare like with like.
pub fn cost_bundle(entries: &[(Good, u32)]) -> BTreeMap<Good, u32> {
    entries
        .iter()
        .copied()
        .filter(|(_, amount)| *amount > 0)
        .collect()
}

/// The good whose `discount`-sized reduction turns `base` into `offered`.
///
/// The resolution re-resolves the owner's answer this way instead of trusting
/// a stored "chosen good": the offered bundle has to be reachable from the
/// live canonical cost, so a tampered or stale decision is refused rather than
/// silently discounting a material the improvement never costs.
pub fn discount_good_for(
    base: &BTreeMap<Good, u32>,
    offered: &BTreeMap<Good, u32>,
    discount: u32,
) -> Option<Good> {
    discounted_cost_options(base, discount)
        .into_iter()
        .find(|(_, cost)| cost == offered)
        .map(|(good, _)| good)
}

/// D096 家具調達人 (Furnisher): the cost of an offered improvement with
/// `discount` removed from its wood cost. Improvements that do not cost wood
/// are left unchanged (the Compendium ruling keeps them eligible).
pub fn d096_wood_discounted_cost(base: &BTreeMap<Good, u32>, discount: u32) -> BTreeMap<Good, u32> {
    let mut cost = base.clone();
    if let Some(wood) = cost.get_mut(&Good::Wood) {
        *wood = wood.saturating_sub(discount);
        if *wood == 0 {
            cost.remove(&Good::Wood);
        }
    }
    cost
}

/// D096 家具調達人 (Furnisher): Major improvements from the market and the
/// owner's hand Minor improvements, each with the wood-only reduction applied
/// and filtered to the ones the owner can pay right now.
pub fn d096_improvement_options(
    card_set: &crate::cards::CardSet,
    player: &crate::model::Player,
    hand: &[String],
    improvement_market: &[crate::model::Improvement],
    round: u8,
    discount: u32,
) -> Vec<crate::pending::MajorOrMinorOption> {
    let mut options: Vec<crate::pending::MajorOrMinorOption> = Vec::new();
    for improvement in improvement_market.iter().copied() {
        let base: BTreeMap<Good, u32> = crate::engine::major_cost(player, improvement)
            .into_iter()
            .filter(|(_, amount)| *amount > 0)
            .collect();
        let cost = d096_wood_discounted_cost(&base, discount);
        if !can_afford(&player.supply, &cost) {
            continue;
        }
        let option = crate::pending::MajorOrMinorOption::Major {
            improvement_id: improvement.id().to_string(),
            cost,
        };
        if !options.contains(&option) {
            options.push(option);
        }
    }
    for card_id in hand {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        if card.kind != crate::cards::CardKind::MinorImprovement {
            continue;
        }
        // A play-time choice (OnPlayChoiceGain) would normally require its
        // own follow-up decision. The granted-action resolver here only pays
        // for and plays the improvement, so such minors are left out instead
        // of presenting an option that cannot complete in this pending path.
        if card
            .effects
            .iter()
            .any(|effect| matches!(effect, crate::cards::CardEffect::OnPlayChoiceGain { .. }))
        {
            continue;
        }
        if !crate::cards::can_play(card_set, card, player, round, 0) {
            continue;
        }
        let Some(base) = crate::cards::card_costs(card, player, 0, None) else {
            continue;
        };
        let cost = d096_wood_discounted_cost(&base, discount);
        if !can_afford(&player.supply, &cost) {
            continue;
        }
        let option = crate::pending::MajorOrMinorOption::Minor {
            card_id: card_id.clone(),
            cost,
        };
        if !options.contains(&option) {
            options.push(option);
        }
    }
    options
}

/// Whether `supply` holds every good listed in `cost`.
pub fn can_afford(supply: &Supply, cost: &BTreeMap<Good, u32>) -> bool {
    cost.iter()
        .all(|(&good, &amount)| supply.get(good) >= amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(entries: &[(Good, u32)]) -> BTreeMap<Good, u32> {
        entries.iter().copied().collect()
    }

    #[test]
    fn each_good_in_the_cost_is_a_discount_candidate() {
        let base = bundle(&[(Good::Wood, 2), (Good::Stone, 1)]);
        let options = discounted_cost_options(&base, 1);
        assert_eq!(options.len(), 2);
        // `BTreeMap` iterates in the model's canonical `Good` order
        // (Wood < Clay < Reed < Stone ...), so the wood branch comes first.
        assert_eq!(options[0].0, Good::Wood);
        assert_eq!(options[0].1, bundle(&[(Good::Wood, 1), (Good::Stone, 1)]));
        assert_eq!(options[1].0, Good::Stone);
        assert_eq!(options[1].1, bundle(&[(Good::Wood, 2)]));
    }

    #[test]
    fn the_reduction_saturates_and_never_goes_negative() {
        // A one-reed improvement becomes free, and the cost bundle keeps no
        // zero-quantity entry.
        let base = bundle(&[(Good::Reed, 1)]);
        let options = discounted_cost_options(&base, 1);
        assert_eq!(options, vec![(Good::Reed, bundle(&[]))]);
        // A larger discount saturates at free instead of underflowing.
        assert_eq!(discounted_cost_options(&base, 3), options);
    }

    #[test]
    fn absent_goods_and_zero_discounts_produce_no_candidates() {
        let base = bundle(&[(Good::Wood, 1)]);
        assert!(discounted_cost_options(&base, 0).is_empty());
        assert!(discounted_cost_options(&bundle(&[]), 1).is_empty());
        // Official Appendix §5 resources are building resources plus grain
        // and vegetables; food is not a resource and never carries the
        // reduction. A food-only cost can still be offered at full cost.
        let crops = bundle(&[(Good::Grain, 1), (Good::Food, 2)]);
        let options = discounted_cost_options(&crops, 1);
        assert_eq!(options, vec![(Good::Grain, bundle(&[(Good::Food, 2)]))]);
        let food_only = bundle(&[(Good::Food, 2)]);
        assert_eq!(offered_costs(&food_only, 1), vec![food_only.clone()]);
        assert_eq!(discount_material(&food_only, &food_only, 1), Some(None));
    }

    #[test]
    fn discount_good_for_recovers_the_reduced_material() {
        let base = bundle(&[(Good::Clay, 2), (Good::Stone, 1)]);
        let clay_off = bundle(&[(Good::Clay, 1), (Good::Stone, 1)]);
        let stone_off = bundle(&[(Good::Clay, 2)]);
        assert_eq!(discount_good_for(&base, &clay_off, 1), Some(Good::Clay));
        assert_eq!(discount_good_for(&base, &stone_off, 1), Some(Good::Stone));
        // The un-discounted, the cheaper and the dearer bundle are all refused.
        assert_eq!(discount_good_for(&base, &base, 1), None);
        let too_cheap = bundle(&[(Good::Clay, 1)]);
        assert_eq!(discount_good_for(&base, &too_cheap, 1), None);
        let too_dear = bundle(&[(Good::Clay, 2), (Good::Stone, 2)]);
        assert_eq!(discount_good_for(&base, &too_dear, 1), None);
    }

    #[test]
    fn a_free_improvement_is_offered_once_without_a_reduction() {
        let base = bundle(&[]);
        assert_eq!(offered_costs(&base, 1), vec![base.clone()]);
        // The resolution accepts exactly that bundle and credits nothing.
        assert_eq!(discount_material(&base, &base, 1), Some(None));
        let tampered = bundle(&[(Good::Wood, 1)]);
        assert_eq!(discount_material(&base, &tampered, 1), None);
        // A cost that does hold a material still yields one bundle per good,
        // and the un-discounted bundle is refused.
        let paid = bundle(&[(Good::Clay, 2)]);
        assert_eq!(offered_costs(&paid, 1), vec![bundle(&[(Good::Clay, 1)])]);
        assert_eq!(discount_material(&paid, &paid, 1), None);
        let reduced = bundle(&[(Good::Clay, 1)]);
        assert_eq!(
            discount_material(&paid, &reduced, 1),
            Some(Some(Good::Clay))
        );
    }

    #[test]
    fn can_afford_checks_every_good() {
        let mut supply = Supply::default();
        supply.set(Good::Wood, 1);
        supply.set(Good::Stone, 1);
        let wood = bundle(&[(Good::Wood, 1)]);
        let both = bundle(&[(Good::Wood, 1), (Good::Stone, 1)]);
        assert!(can_afford(&supply, &wood));
        assert!(can_afford(&supply, &both));
        let two_wood = bundle(&[(Good::Wood, 2)]);
        assert!(!can_afford(&supply, &two_wood));
        let missing_clay = bundle(&[(Good::Stone, 1), (Good::Clay, 1)]);
        assert!(!can_afford(&supply, &missing_clay));
        assert!(can_afford(&supply, &bundle(&[])));
    }
}
