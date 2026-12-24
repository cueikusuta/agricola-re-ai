// E128 馬具屋 (Saddler) - per-card definition (Issue #3359).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text):
//   「大きい進歩を建設するたびに、食料1を支払うことで畑1を耕せる。」
// Each time you build a major improvement, you may pay 1 food to plow 1 field.
//
// Cost: none, 0 printed points.
// Post-play destination: played_area.
// Spec: data/bga-card-specs/E128.json.
// Test cases: E128-normal, E128-minor-no-trigger, E128-no-food, E128-declined.

use crate::cards::{CardDefinition, CardEffect, CardKind, PlowFieldTrigger, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for E128 馬具屋 (Saddler).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E128".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PlowField {
            trigger: PlowFieldTrigger::AfterMajorImprovement,
            amount: 1,
            optional: true,
            once_per_game: false,
            cost: Some((Good::Food, 1)),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_after_clay_construction_with_accumulations;
    use crate::cards::{CardEffect, CardKind, CardSet, PlowFieldTrigger, PostPlayDestination};
    use crate::model::{Config, Game, Good, Improvement};
    use crate::pending::PendingKind;
    use std::collections::BTreeMap;

    fn test_game_with_e128(food: u32) -> (Game, CardSet) {
        let mut game = Game::new(Config::new(2, 12345));
        game.players[0].played_cards.push("E128".to_owned());
        game.players[0].supply.set(Good::Food, food);
        let card_set = CardSet::from_definitions(vec![card_definition()]);
        (game, card_set)
    }

    #[test]
    fn e128_definition_matches_spec() {
        let def = card_definition();
        assert_eq!(def.id, "E128");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterMajorImprovement,
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((Good::Food, 1)),
            }]
        );
    }

    #[test]
    fn e128_normal_opens_optional_plow_pending_on_major_build() {
        let (mut game, card_set) = test_game_with_e128(2);
        let mut accumulations = BTreeMap::new();
        let pending = dispatch_after_clay_construction_with_accumulations(
            &mut game,
            0,
            Improvement::Fireplace2,
            &card_set,
            &mut accumulations,
        )
        .expect("dispatch succeeds");
        assert_eq!(pending.len(), 1);
        match &pending[0].kind {
            PendingKind::PlowFields {
                source_card,
                amount,
                cost,
                once_per_game,
                valid_sites,
                ..
            } => {
                assert_eq!(source_card, "E128");
                assert_eq!(*amount, 1);
                assert_eq!(*cost, Some((Good::Food, 1)));
                assert!(!once_per_game);
                assert!(!valid_sites.is_empty());
            }
            other => panic!("expected PlowFields pending, got {other:?}"),
        }
    }

    #[test]
    fn e128_no_food_does_not_open_pending() {
        let (mut game, card_set) = test_game_with_e128(0);
        let mut accumulations = BTreeMap::new();
        let pending = dispatch_after_clay_construction_with_accumulations(
            &mut game,
            0,
            Improvement::Fireplace2,
            &card_set,
            &mut accumulations,
        )
        .expect("dispatch succeeds");
        assert!(pending.is_empty());
    }
}
