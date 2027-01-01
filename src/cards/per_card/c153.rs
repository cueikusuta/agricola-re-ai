// C153 原型製作者 (Pattern Maker) - per-card definition (Issue #3272).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-specs/C153.json, review.status bga_checked):
//   他のプレイヤーが改築するたび、自分の木材2を粒食1・食料1・ボーナス点1と
//   交換できる。（任意）
// Each time another player renovates, you can exchange exactly 2 wood for
// 1 grain, 1 food, and 1 bonus point. Optional (decision owner = owner).
//
// Cost: none. Points: 0. Post-play: played_area.
// Eligibility per spec: 4 players only (metadata; the engine has no
// player-count gate on the reaction itself).
//
// Timing/mechanism: spec trigger `after_renovation`, condition `other_player_only`,
// optional, frequency every_use, duration permanent, snapshot after_event.
// The declarative V01 rule is retained for definition tests, but C153 is not
// collected into automatic renovation reactions. Its live owner-choice offer
// is dispatched from `src/card_events/dispatch/construction.rs` after the
// acting player's After/Interrupt scans.
//
// The existing pool hold is intentional: this OtherPlayerInterruptCard stays
// out of dealt pools and is seated explicitly in the canonical 4p fixtures.
//
// Test contract: data/bga-card-tests/C153.json (C153-normal, effect_only).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for C153 原型製作者 (Pattern Maker).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C153".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OtherPlayerInterruptCard {
            kind:
                crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C153PatternMaker,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards, CardEffect, CardKind,
        CardSet, PostPlayDestination,
    };
    use crate::model::{Good, House, Player};
    use crate::other_player_interrupt_t3_ops::c153_exchange_on_other_renovation;
    use crate::registry::build_default_registry;
    use crate::renovation_reaction_ops::{
        apply_renovation_reactions, c153_pattern_maker_rule, collect_renovation_reactions,
        RenovationReactionEffect, RenovationReactionRule,
    };
    use crate::trigger_phase::{
        ActorScope, TriggerFrequency, TriggerSnapshotTiming, V01TriggerKind,
    };

    const C153: &str = "C153";

    fn c153_set() -> CardSet {
        let mut set = card_set_for_game(4, true);
        set.definitions.push(card_definition());
        set
    }

    #[test]
    fn c153_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, C153);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no cost");
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C153PatternMaker,
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn c153_is_registered_but_remains_pool_held() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == C153));
        assert!(verified_band_c_cards().iter().any(|card| card.id == C153));
        let registry = build_default_registry().expect("default registry must build");
        assert!(registry.card_id(C153).is_some());
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(C153).is_none(),
                "the existing pool hold remains in effect for {players} players"
            );
        }
    }

    #[test]
    fn c153_rule_declares_v01_after_renovation_other_player_any_target() {
        let r = c153_pattern_maker_rule(0);
        assert_eq!(r.card_id, C153);
        assert_eq!(r.spec.kind, V01TriggerKind::AfterRenovation);
        assert_eq!(r.spec.actor_scope, ActorScope::OtherPlayerOnly);
        assert_eq!(r.spec.condition.renovation_target, None);
        assert_eq!(r.spec.frequency, TriggerFrequency::Unlimited);
        assert_eq!(
            r.spec.effective_snapshot_timing(),
            TriggerSnapshotTiming::AfterEvent
        );
        assert_eq!(
            r.effect,
            RenovationReactionEffect::PayWoodGainGrainFoodAndPoints { wood_cost: 2 }
        );
    }

    #[test]
    fn v01_rule_matches_other_player_renovation_of_any_material() {
        let r = c153_pattern_maker_rule(0);
        assert!(r.matches(1, House::Wood, House::Clay));
        assert!(r.matches(1, House::Clay, House::Stone));
        assert!(r.matches(2, House::Wood, House::Stone));
        assert!(!r.matches(0, House::Wood, House::Clay));
        assert!(!r.matches(0, House::Clay, House::Stone));
    }

    #[test]
    fn c153_is_not_an_automatic_renovation_reaction() {
        let card_set = c153_set();
        let mut players = vec![
            Player::new(0, 4),
            Player::new(1, 4),
            Player::new(2, 4),
            Player::new(3, 4),
        ];
        players[0].supply.set(Good::Wood, 2);
        players[0].played_cards.push(C153.to_string());
        assert!(collect_renovation_reactions(&card_set, &players).is_empty());

        // A manually constructed legacy rule must not reintroduce the old
        // silent payment path either.
        let rules = vec![c153_pattern_maker_rule(0)];
        let before = players.clone();
        let outcomes =
            apply_renovation_reactions(&mut players, &rules, 1, House::Wood, House::Clay);
        assert_eq!(outcomes.len(), 1);
        assert!(!outcomes[0].applied);
        assert_eq!(players, before);
    }

    #[test]
    fn explicit_exchange_is_atomic_and_requires_another_player() {
        // Zero starting food keeps the exact-gain assertions meaningful: the
        // printed exchange grants exactly 1 grain, 1 food, and 1 bonus point
        // on top of the owner's current supply.
        let mut owner = Player::new(0, 0);
        owner.supply.set(Good::Wood, 2);
        c153_exchange_on_other_renovation(&mut owner, 1, 0)
            .expect("another seat can trigger the explicit exchange");
        assert_eq!(owner.supply.get(Good::Wood), 0);
        assert_eq!(owner.supply.get(Good::Grain), 1);
        assert_eq!(owner.supply.get(Good::Food), 1);
        assert_eq!(owner.bonus_points, 1);

        let mut poor = Player::new(0, 4);
        poor.supply.set(Good::Wood, 1);
        let before = poor.clone();
        assert!(c153_exchange_on_other_renovation(&mut poor, 1, 0).is_err());
        assert_eq!(poor, before, "unaffordable exchange changes nothing");

        let mut own = Player::new(0, 4);
        own.supply.set(Good::Wood, 2);
        let before = own.clone();
        assert!(c153_exchange_on_other_renovation(&mut own, 0, 0).is_err());
        assert_eq!(own, before, "the owner's own renovation cannot trigger it");
    }

    #[test]
    fn serde_rule_round_trip() {
        let r = c153_pattern_maker_rule(0);
        let json = serde_json::to_string(&r).expect("serialize");
        let parsed: RenovationReactionRule = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, r);
    }

    #[test]
    fn c153_definition_round_trips_through_card_set_validation() {
        let set = c153_set();
        set.validate(4)
            .expect("4-player custom card set with C153 is valid");
    }
}
