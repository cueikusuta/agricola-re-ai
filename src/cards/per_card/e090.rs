// E090 肥料収集家 (Dung Collector) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Effect (own words, from the ledger card_text row E090): when the owner's
// breeding phase yields 2 or more newborn animals, the owner may pay 1 food
// to plow 1 field. The card stays in the played area.
//
// Mechanism: the printed definition carries no vocabulary effect
// (`effects: vec![]`, the same shape as B029). The effect is carried by the
// harvest breeding plan: `BreedingPlan::e090_plows` (src/breeding.rs)
// validates that E090 is played, that the phase yields at least 2 newborns,
// that the food can be paid, and that an empty field site exists (adjacent
// to an existing field, as the Farmland rule requires for cards that do not
// say otherwise); then it pays and plows. The plan is the harvest's
// `HarvestBreedingPlans` decision, so the human and replay paths share it.
//
// Timing resolution (U-6, see data/bga-card-specs/E090.json review.notes):
// a harvest has one breeding phase and one breeding species yields at most
// one newborn per phase, so the 2-newborn condition is judged on the whole
// phase and the payment happens at most once per harvest.
//
// Spec: data/bga-card-specs/E090.json; contract cases: data/bga-card-tests/E090.json
// (`E090-normal`, `E090-single-offspring`, `E090-multiple-breeding`).
//
// The legacy `HardCluster2Card::E090DungCollector` arm in
// src/hard_cluster_2_ops.rs stays for serde/replay compatibility with old
// saves, but its definition left `cluster_two_cards()`; this file is the
// canonical definition and joins the default pool through build.rs.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E090 肥料収集家 (Dung Collector).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E090".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::model::{Animal, Pasture, Player, Tile};

    const CARD: &str = "E090";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E090.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E090.json"
    ));

    fn e090_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// A farm with one existing field (cell 0), two pastures holding 2 sheep
    /// (cells 2-3) and 2 boar (cells 4 and 9): two breeding species, so the
    /// breeding phase can yield up to two newborns.
    fn breeding_farm(food: u32) -> Player {
        let mut player = Player::new(0, 0);
        player.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[2].tile = Tile::Pasture { id: 0 };
        player.farm[3].tile = Tile::Pasture { id: 0 };
        player.farm[4].tile = Tile::Pasture { id: 1 };
        player.farm[9].tile = Tile::Pasture { id: 1 };
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        player.pastures.push(Pasture {
            id: 1,
            cells: vec![4, 9],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        player.supply.food = food;
        player.played_cards.push("E090".to_owned());
        player
    }

    /// A farm with a single breeding species: only one newborn is possible.
    fn single_species_farm(food: u32) -> Player {
        let mut player = Player::new(0, 0);
        player.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[2].tile = Tile::Pasture { id: 0 };
        player.farm[3].tile = Tile::Pasture { id: 0 };
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        player.supply.food = food;
        player.played_cards.push("E090".to_owned());
        player
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e090_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects, vec![]);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E090 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "肥料収集家");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "breeding");
        assert_eq!(effect["conditions"][0]["predicate"], "offspring_at_least");
        assert_eq!(effect["conditions"][0]["params"]["n"], 2);
        assert_eq!(effect["steps"][0]["params"]["action"], "may_pay_1_food_to_plow_1_field");
        assert_eq!(effect["optional"], true);

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E090 contract");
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
        assert_eq!(
            contract,
            vec!["E090-normal", "E090-single-offspring", "E090-multiple-breeding"]
        );
    }

    #[test]
    fn e090_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    #[test]
    fn e090_is_collected_into_the_game_card_set_at_every_count() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E090 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play legality ----------------

    #[test]
    fn e090_needs_no_cost_and_no_round_gate() {
        let set = e090_set();
        let card = set.definition(CARD).expect("E090 in set");
        assert!(can_play(&set, card, &Player::new(0, 0), 1, 0), "round 1");
        assert!(can_play(&set, card, &Player::new(0, 0), 14, 0), "round 14");
    }

    // ---------------- breeding effect (contract cases) ----------------

    /// Contract `E090-normal`: 2 newborns in the harvest, 1 food paid, 1 field
    /// plowed next to the existing field.
    #[test]
    fn e090_normal_two_newborns_pay_one_food_and_plow_one_field() {
        let mut player = breeding_farm(3);
        let mut plan = BreedingPlan::simple(&player);
        assert!(plan.offspring_at_least(2));
        plan.e090_plows = 1;
        plan.apply(&mut player).expect("E090 plow on 2 newborns");
        assert_eq!(player.supply.food, 2);
        assert_eq!(player.fields(), 2);
    }

    /// Contract `E090-single-offspring`: one newborn does not trigger the card,
    /// so no food is paid and no field is plowed.
    #[test]
    fn e090_single_offspring_does_not_trigger() {
        let mut player = single_species_farm(3);
        let mut plan = BreedingPlan::simple(&player);
        assert!(!plan.offspring_at_least(2));
        plan.e090_plows = 1;
        assert!(plan.apply(&mut player).is_err());
        assert_eq!(player.supply.food, 3);
        assert_eq!(player.fields(), 1);

        // Declining (0 plows) still lets the one newborn breed normally.
        let mut declined = single_species_farm(3);
        BreedingPlan::simple(&declined)
            .apply(&mut declined)
            .expect("plain breeding without E090");
        assert_eq!(declined.supply.food, 3);
        assert_eq!(declined.fields(), 1);
        assert_eq!(declined.animal_count(Animal::Sheep), 3);
    }

    /// Contract `E090-multiple-breeding`: the card pays once per harvest, so
    /// two harvests that each yield 2 newborns pay twice.
    #[test]
    fn e090_multiple_breeding_pays_once_per_harvest() {
        let mut player = breeding_farm(5);
        let mut first = BreedingPlan::simple(&player);
        first.e090_plows = 1;
        first.apply(&mut player).expect("harvest 1");
        assert_eq!(player.supply.food, 4);
        assert_eq!(player.fields(), 2);

        let mut second = BreedingPlan::simple(&player);
        assert!(second.offspring_at_least(2));
        second.e090_plows = 1;
        second.apply(&mut player).expect("harvest 2");
        assert_eq!(player.supply.food, 3);
        assert_eq!(player.fields(), 3);
    }

    /// One harvest has one breeding phase: a second payment in the same plan
    /// fails closed and leaves the state unchanged.
    #[test]
    fn e090_refuses_a_second_payment_in_the_same_harvest() {
        let mut player = breeding_farm(5);
        let mut plan = BreedingPlan::simple(&player);
        plan.e090_plows = 2;
        assert!(plan.apply(&mut player).is_err());
        assert_eq!(player.supply.food, 5);
        assert_eq!(player.fields(), 1);
        assert_eq!(player.animal_count(Animal::Sheep), 2);
    }

    /// Without E090 in the played area the plan fails closed, even with two
    /// newborns and enough food.
    #[test]
    fn e090_requires_the_card_to_be_played() {
        let mut player = breeding_farm(3);
        player.played_cards.clear();
        let mut plan = BreedingPlan::simple(&player);
        plan.e090_plows = 1;
        assert!(plan.apply(&mut player).is_err());
        assert_eq!(player.supply.food, 3);
        assert_eq!(player.fields(), 1);
    }

    /// With no food the payment cannot be made and nothing else changes.
    #[test]
    fn e090_without_food_fails_closed() {
        let mut player = breeding_farm(0);
        let mut plan = BreedingPlan::simple(&player);
        plan.e090_plows = 1;
        assert!(plan.apply(&mut player).is_err());
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.fields(), 1);
        assert_eq!(player.animal_count(Animal::Boar), 2);
    }
}
