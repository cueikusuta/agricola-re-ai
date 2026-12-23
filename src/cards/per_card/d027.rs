// D027 再教育 (Retraining) - per-card definition (Issue #3046, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Migrated from band_d.rs. The printed cost, points, and prerequisite used to
// be that band literal, and the retraining swap already lives in the
// card-dedicated op `anytime_free_action_ops::apply_retraining_major_swap`.
// Keeping both a band literal and this file would be a duplicate definition
// site that scripts/audit_card_reachability.py --check rejects.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D027 再教育 (Retraining).
///
/// Minor improvement, cost 1 food, 1 printed point, prerequisite 職業1
/// (`CardRequirement::MinimumOccupations(1)`). Printed text (authoritative
/// source: `data/bga-card-base-ledger.csv` row D027 `card_text`):
/// 「改築した手番の終わりに、自分の家具製作所を製陶所と交換するか、自分の製陶所を
/// カゴ製作所と交換することができる。」
///
/// The exchange has no `CardEffect` variant on purpose (Issue #3046 keeps the
/// effect vocabulary untouched): the card-dedicated op
/// `crate::anytime_free_action_ops::apply_retraining_major_swap` returns the
/// owned craft improvement (家具製作所 Joinery / 製陶所 Pottery) to the shared
/// market and takes the upgrade (製陶所 Pottery / カゴ製作所 Basketry) from it.
/// `registry::RegisteredCard::has_unwired_gameplay_effect` keeps D027
/// catalogued but undealt until a live end-of-renovation decision offers that
/// swap, which is the state this file's definition lands in.
///
/// Reached through the build.rs per-card collector: `verified_band_a_cards`
/// appends every non-C per-card definition, so the default registry keeps
/// registering D027 exactly once at the same external id (and therefore the
/// same card id and deal-pool composition) as before the migration.
/// Spec: data/bga-card-specs/D027.json; contract cases:
/// data/bga-card-tests/D027.json (`D027-furniture-to-pottery`,
/// `D027-pottery-to-basket`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D027".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 1,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(1),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::anytime_free_action_ops::{apply_retraining_major_swap, RetrainingSwap};
    use crate::cards::{
        all_per_card_definitions, play, CardEffect, CardKind, CardRequirement, CardSet,
        PostPlayDestination,
    };
    use crate::model::{Good, Improvement, Player};

    /// Ledger `data/bga-card-base-ledger.csv` row D027 is the authoritative
    /// transcription: minor improvement, cost food 1, prerequisite 職業1, 1
    /// printed point, and the 改築後 家具製作所→製陶所 / 製陶所→カゴ製作所 swap.
    #[test]
    fn d027_definition_matches_the_ledger_row() {
        let definition = card_definition();
        assert_eq!(definition.id, "D027");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 1)]);
        assert_eq!(definition.points, 1);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite { rule }] => {
                assert_eq!(*rule, CardRequirement::MinimumOccupations(1));
            }
            other => panic!("unexpected D027 effects: {other:?}"),
        }
    }

    /// The printed 職業1 prerequisite is enforced by the legacy play
    /// projection, so a player without an occupation cannot play the card.
    #[test]
    fn d027_cannot_play_without_an_occupation() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut hand = vec!["D027".to_string()];
        let mut player = Player::new(0, 0);
        player.supply.food = 1; // enough for the printed cost
        let old_player = player.clone();
        let kind = CardKind::MinorImprovement;
        let played = play(&set, &mut hand, &mut player, "D027", kind, 0, 0);
        assert!(played.is_err());
        assert_eq!(player, old_player);
    }

    /// The printed effect (contract cases `D027-furniture-to-pottery` and
    /// `D027-pottery-to-basket`): each swap returns the owned craft improvement
    /// to the shared market and takes the upgraded one from it.
    #[test]
    fn d027_retraining_major_swap_roundtrip() {
        let mut owned = vec![Improvement::Joinery];
        let mut market = vec![Improvement::Pottery, Improvement::Basketry];
        apply_retraining_major_swap(&mut owned, &mut market, RetrainingSwap::JoineryToPottery)
            .unwrap();
        assert_eq!(owned, vec![Improvement::Pottery]);
        assert!(market.contains(&Improvement::Joinery));
        assert!(!market.contains(&Improvement::Pottery));

        apply_retraining_major_swap(&mut owned, &mut market, RetrainingSwap::PotteryToBasketry)
            .unwrap();
        assert_eq!(owned, vec![Improvement::Basketry]);
        assert!(market.contains(&Improvement::Pottery));
        assert!(!market.contains(&Improvement::Basketry));

        // The source must be owned: 家具製作所 already left the hand.
        assert!(apply_retraining_major_swap(
            &mut owned,
            &mut market,
            RetrainingSwap::JoineryToPottery
        )
        .is_err());
        assert_eq!(owned, vec![Improvement::Basketry]);
    }

    /// Owning the source is not enough: the upgrade must still sit in the
    /// shared market, and a rejected swap leaves both sides untouched.
    #[test]
    fn d027_retraining_swap_requires_the_target_in_the_market() {
        let mut owned = vec![Improvement::Pottery];
        let mut market = vec![Improvement::Joinery];
        let owned_before = owned.clone();
        let market_before = market.clone();
        assert!(apply_retraining_major_swap(
            &mut owned,
            &mut market,
            RetrainingSwap::PotteryToBasketry
        )
        .is_err());
        assert_eq!(owned, owned_before);
        assert_eq!(market, market_before);
    }

    /// Issue #3046 completion condition: build.rs collects the definition
    /// exactly once, so the migration leaves no second literal behind.
    #[test]
    fn d027_is_collected_exactly_once_by_the_per_card_registry() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == "D027")
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
    }

    /// The band-A per-card chain carries D027 into the default registry, which
    /// keeps the catalogued-but-undealt contract of
    /// tests/unified_deal_pool.rs intact (registry.rs marks the card unwired).
    #[test]
    fn d027_reachable_through_the_default_registry() {
        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external("D027")
            .expect("D027 must stay catalogued in the default registry");
        assert_eq!(card.points, 1);
        assert_eq!(card.to_card_definition(), card_definition());
    }
}
