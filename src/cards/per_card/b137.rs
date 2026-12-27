// B137 卸売業者 (Wholesaler) - per-card definition (Issue #3373).
// Plain line comments only: this file is included by build.rs.
//
// The ledger text places one vegetable, one boar, one stone, and one cattle on
// the card. Each use of an action-space card revealed on round spaces 8-11
// takes its corresponding token. The standard stage layout puts Vegetable
// Seeds/Pig Market on 8-9 and Eastern Quarry/Cattle Market on 10-11. Western
// Quarry is stage 2 and is not a B137 trigger.
//
// The tokens use the existing unordered `CardStackLoadMultiset` vocabulary.
// The after-worker engine hook in `b137_wholesaler_ops` owns named-token
// removal and normal animal accommodation; no new common effect variant is
// needed. The trailing player-count prerequisite keeps this card out of the
// two-player pool while allowing the ledger's 3/4-player eligibility.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::b137_wholesaler_ops::B137_INITIAL_TOKENS;

/// Returns the CardDefinition for B137 卸売業者 (Wholesaler).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B137".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::CardStackLoadMultiset {
                tokens: B137_INITIAL_TOKENS.to_vec(),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::b137_wholesaler_ops::{
        b137_token_for_revealed_space, B137_INITIAL_TOKENS,
    };
    use crate::card_stack::CardStackToken;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, CardRequirement,
        PostPlayDestination,
    };
    use crate::model::{Animal, Good, RoundCard, Space};
    use crate::registry::build_default_registry;

    const CARD: &str = "B137";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B137.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B137.json"
    ));

    #[test]
    fn b137_definition_matches_the_reconciled_spec_and_contract() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B137 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["review"]["implementation_status"], "tested");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B137 test contract");
        assert_eq!(contract["card_id"], CARD);
        assert!(!contract["cases"].as_array().expect("cases").is_empty());

        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::CardStackLoadMultiset {
                    tokens: B137_INITIAL_TOKENS.to_vec(),
                },
            ]
        );
    }

    #[test]
    fn b137_is_collected_and_dealt_only_from_three_players() {
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .filter(|definition| definition.id == CARD)
                .count(),
            1
        );
        let registry = build_default_registry().expect("default registry builds");
        let entry = registry.get_by_external(CARD).expect("B137 catalog entry");
        assert_eq!(entry.to_card_definition(), card_definition());
        assert!(entry
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::CardStackLoadMultiset { .. })),
            "B137 uses the live multiset loading path"
        );
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
    }

    #[test]
    fn b137_uses_only_the_four_spaces_revealed_on_round_spaces_eight_through_eleven() {
        let mut revealed = vec![RoundCard::MajorImprovement; 11];
        revealed[6] = RoundCard::VegetableSeeds;
        revealed[7] = RoundCard::PigMarket;
        revealed[8] = RoundCard::EasternQuarry;
        revealed[9] = RoundCard::CattleMarket;
        revealed[10] = RoundCard::WesternQuarry;

        assert_eq!(
            b137_token_for_revealed_space(Space::VegetableSeeds, &revealed),
            None,
            "a stage-3 space revealed on round 7 is outside B137's text"
        );
        assert_eq!(
            b137_token_for_revealed_space(Space::PigMarket, &revealed),
            Some(CardStackToken::Animal(Animal::Boar))
        );
        assert_eq!(
            b137_token_for_revealed_space(Space::EasternQuarry, &revealed),
            Some(CardStackToken::Good(Good::Stone))
        );
        assert_eq!(
            b137_token_for_revealed_space(Space::CattleMarket, &revealed),
            Some(CardStackToken::Animal(Animal::Cattle))
        );
        assert_eq!(
            b137_token_for_revealed_space(Space::WesternQuarry, &revealed),
            None,
            "Western Quarry never becomes B137's stone trigger"
        );
        assert_eq!(
            b137_token_for_revealed_space(Space::Forest, &revealed),
            None
        );
    }
}
