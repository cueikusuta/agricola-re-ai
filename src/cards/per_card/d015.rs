// D015 Clay Supports (minor improvement) - per-card definition (Issue #3551).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D015 Clay Supports.
///
/// Minor improvement, cost 2 wood, 0 printed points, no prerequisites. Each
/// time a clay (brick) room is built the owner may pay clay 2 + wood 1 +
/// reed 1 instead of the standard clay 5 + reed 2; the substitution is
/// optional (the standard cost is paid when it is affordable) and never
/// stacks with D121. The charge site in `engine::construction` consults
/// `played_cards` directly, like D121, so the passive handler is a no-op.
///
/// Registration: build.rs auto-collects this file into
/// all_per_card_definitions(). verified_band_d_cards() chains exactly this
/// id at its tail and verified_band_a_cards() drops the id by exact id (the
/// D056 shape), so the registered pools collect the card exactly once.
///
/// Spec: data/bga-card-specs/D015.json; contract: data/bga-card-tests/D015.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D015".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ClaySupportsClayRoomCostOverride,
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
        can_renovate_player_with_cost,
    };
    use crate::model::{Good, House, Player, Tile};

    const CARD: &str = "D015";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D015.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D015.json"
    ));

    /// Register the card on the played-cards list, the same read path the
    /// production charge site uses.
    fn grant(p: &mut Player, id: &str) {
        p.played_cards.push(id.to_string());
    }

    #[test]
    fn d015_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "D015");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 2)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::Passive {
                rule: PassiveRule::ClaySupportsClayRoomCostOverride
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D015 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 2 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "when_buying");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["conditions"][0]["predicate"], "house_is");
        assert_eq!(effect["conditions"][0]["params"]["house"], "clay");
        let step = &effect["steps"][0]["params"];
        assert_eq!(effect["steps"][0]["operation"], "discount_cost");
        assert_eq!(step["scope"], "clay_room");
        assert_eq!(
            step["cost_override"],
            serde_json::json!([
                { "good": "clay", "amount": 2 },
                { "good": "wood", "amount": 1 },
                { "good": "reed", "amount": 1 }
            ])
        );
        assert_eq!(
            step["standard_cost"],
            serde_json::json!([
                { "good": "clay", "amount": 5 },
                { "good": "reed", "amount": 2 }
            ])
        );
        assert_eq!(step["non_stacking_with"], serde_json::json!(["D121"]));
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D015 contract");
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
        for required in ["D015-normal", "D015-not-clay-room", "D015-decline"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    // Issue #3551 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d015_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(): the registered game set must contain D015
    // at every player count (spec eligibility 2/3/4 = yes), and band D --
    // not band A -- must be the band output that carries it (band A drops
    // the id by exact id).
    #[test]
    fn d015_is_collected_into_the_game_card_set_through_band_d() {
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D015 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 2)]);
            assert_eq!(card.points, 0);
            assert_eq!(
                card.effects,
                vec![CardEffect::Passive {
                    rule: PassiveRule::ClaySupportsClayRoomCostOverride
                }]
            );
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
        let in_band_d: Vec<_> = verified_band_d_cards()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(
            in_band_d.len(),
            1,
            "band D chains exactly one D015 for its protected consumers"
        );
        assert!(!verified_band_a_cards().iter().any(|card| card.id == CARD));
    }

    // Contract D015-normal: with only the substitute bundle affordable, the
    // room is built paying clay 2 + wood 1 + reed 1.
    #[test]
    fn d015_normal_substitute_cost_when_standard_unaffordable() {
        let mut p = Player::new(0, 0);
        p.house = House::Clay;
        grant(&mut p, "D015");
        p.supply.clay = 2;
        p.supply.wood = 1;
        p.supply.reed = 1;
        assert!(can_build_room_with_reed_discount(&p, 0));
        build_room_with_reed_discount(&mut p, 1, 0).expect("D015 substitute pays");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 0);
        assert!(matches!(p.farm[1].tile, Tile::Room));
    }

    // Contract D015-decline: the substitution is optional, so when the
    // standard cost (clay 5 + reed 2) is affordable it is paid instead
    // and no wood is spent on the room.
    #[test]
    fn d015_decline_pays_standard_cost_when_affordable() {
        let mut p = Player::new(0, 0);
        p.house = House::Clay;
        grant(&mut p, "D015");
        p.supply.clay = 5;
        p.supply.reed = 2;
        p.supply.wood = 1;
        build_room_with_reed_discount(&mut p, 1, 0).expect("standard clay room");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.supply.wood, 1, "no wood spent on the standard cost");
    }

    // Contract D015-not-clay-room: the override only applies to clay-room
    // construction; a wooden room keeps its standard cost and cannot be
    // paid with the D015 bundle.
    #[test]
    fn d015_not_clay_room_does_not_apply_to_wood_room() {
        let mut p = Player::new(0, 0);
        grant(&mut p, "D015");
        p.supply.wood = 5;
        p.supply.clay = 2;
        p.supply.reed = 1;
        assert!(!can_build_room_with_reed_discount(&p, 0));
        assert!(build_room_with_reed_discount(&mut p, 1, 0).is_err());
        assert_eq!(p.supply.wood, 5);
        assert_eq!(p.supply.clay, 2);
    }

    // The override never applies to a renovation.
    #[test]
    fn d015_does_not_apply_to_renovation() {
        let mut p = Player::new(0, 0);
        p.farm[1].tile = Tile::Room;
        grant(&mut p, "D015");
        p.supply.clay = 2;
        p.supply.wood = 1;
        p.supply.reed = 1;
        assert!(
            !can_renovate_player_with_cost(&p, crate::cards::RenovateCost::Normal, None),
            "D015 only replaces the clay-room building cost, never a renovation"
        );
    }

    // Non-stacking with D121: exactly one bundle's price is paid, never a
    // combination of the two.
    #[test]
    fn d015_does_not_stack_with_d121() {
        let mut p = Player::new(0, 0);
        p.house = House::Clay;
        grant(&mut p, "D015");
        grant(&mut p, "D121");
        p.supply.clay = 3;
        p.supply.reed = 2;
        build_room_with_reed_discount(&mut p, 1, 0).expect("D121 clay room");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.reed, 0);

        let mut p = Player::new(0, 0);
        p.house = House::Clay;
        grant(&mut p, "D015");
        grant(&mut p, "D121");
        p.supply.clay = 2;
        p.supply.wood = 1;
        p.supply.reed = 2;
        build_room_with_reed_discount(&mut p, 1, 0).expect("D015 substitute clay room");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 1, "D015 paid exactly 1 reed, once");
    }
}
