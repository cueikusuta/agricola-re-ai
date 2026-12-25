use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::model::Good;
use crate::space::Space;

/// Returns the CardDefinition for D125 Forest Trader.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D125".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerOptionalBuyBuildingResource {
            spaces: vec![
                Space::Forest,
                Space::Copse,
                Space::Grove,
                Space::ClayPit,
                Space::Hollow,
            ],
            wood_clay_reed_food_cost: 1,
            stone_food_cost: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, verified_band_d_cards,
        CardEffect, CardKind, PassiveRule, PostPlayDestination,
    };
    use crate::engine::{
        build_room_with_reed_discount, can_build_room_with_reed_discount,
    };
    use crate::model::{Good, House, Player, Tile};
    use crate::space::Space;

    const CARD: &str = "D125";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/D125.json"));
    const TESTS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/D125.json"));

    fn grant(p: &mut Player, id: &str) {
        p.played_cards.push(id.to_string());
    }

    #[test]
    fn d125_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "D125");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterWorkerOptionalBuyBuildingResource {
                spaces: vec![
                    Space::Forest,
                    Space::Copse,
                    Space::Grove,
                    Space::ClayPit,
                    Space::Hollow,
                ],
                wood_clay_reed_food_cost: 1,
                stone_food_cost: 2,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D125 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "after_worker_optional_buy_building_resource");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([
                {"good": "food", "amount": 1},
                {"good": "stone", "amount": 2}
            ])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_optional_buy_building_resource");
        assert_eq!(effect["optional"], true);
        assert_eq!(
            effect["conditions"][0]["predicate"],
            "space_is_one_of",
        );
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            vec![
                "Forest",
                "Copse",
                "Grove",
                "ClayPit",
                "Hollow",
            ]
        );
        let step = &effect["steps"][0]["params"];
        assert_eq!(step["operation"], "buy_building_resource");
        assert_eq!(
            step["cost_override"],
            serde_json::json!([
                {"good": "wood", "amount": 1},
                {"good": "clay", "amount": 1},
                {"good": "reed", "amount": 1},
                {"good": "stone", "amount": 2}
            ])
        );
        assert_eq!(
            step["standard_cost"],
            serde_json::json!([
                {"good": "food", "amount": 1},
                {"good": "stone", "amount": 2}
            ])
        );

        let test_cases: Vec<&str> = tests["cases"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"].as_array().unwrap().iter().map(|i| i.as_str().unwrap()).collect();
        assert_eq!(test_cases, spec_ids, "spec ids must match the contract");

        for required in ["D125-wood-accumulation-buy-reed", "D125-brick-accumulation-buy-stone"] {
            assert!(test_cases.contains(&required), "required case {} must stay", required);
        }
    }

    #[test]
    fn d125_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    #[test]
    fn d125_is_collected_into_the_game_card_set_through_band_d() {
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).unwrap_or_else(|| panic!("D125 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
            assert_eq!(
                card.effects,
                vec![CardEffect::AfterWorkerOptionalBuyBuildingResource {
                    spaces: vec![
                        Space::Forest,
                        Space::Copse,
                        Space::Grove,
                        Space::ClayPit,
                        Space::Hollow,
                    ],
                    wood_clay_reed_food_cost: 1,
                    stone_food_cost: 2,
                }]
            );
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
        let in_band_d: Vec<_> = verified_band_d_cards()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(in_band_d.len(), 1, "band D chains exactly one D125 for its protected consumers");
        assert!(!verified_band_a_cards().iter().any(|card| card.id == CARD));
    }
}