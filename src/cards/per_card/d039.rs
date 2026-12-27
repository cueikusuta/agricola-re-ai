// D039 トリュフスライサー (Truffle Slicer) - per-card definition (Issue #3048,
// wave 1a). Plain line comments only: this file is pulled in via `include!`
// inside a generated `mod` block, where inner doc comments (`//!`) fail with
// E0753.
//
// Spec: data/bga-card-specs/D039.json; contract cases:
// data/bga-card-tests/D039.json. The ledger keeps
// `implementation_status: not_started` for this wave and the spec JSON must
// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
// flip is left to the batch step that owns the ledger CSV.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ResourceAmount,
    SpendResourceOption, SpendResourceTrigger,
};
use crate::model::{Good, Space};

/// Wood accumulation spaces whose use triggers the Truffle Slicer purchase.
const WOOD_ACCUMULATION_SPACES: [Space; 3] = [Space::Forest, Space::Copse, Space::Grove];

/// Returns the CardDefinition for D039 トリュフスライサー (Truffle Slicer).
///
/// Minor improvement, cost 1 wood, 0 printed points, prerequisite round 8
/// (`CardRequirement::MinimumRound(8)`). Printed text (authoritative source:
/// `data/bga-card-base-ledger.csv` row D039 `card_text`):
/// 「木材の累積スペースを使用するたび、猪1を持っているなら、追加で食料1を支払って
/// ボーナス1点を購入できる。」
///
/// Each time the owner uses a wood accumulation space (Forest / Copse /
/// Grove), if they own at least one wild boar they may, as an optional
/// in-space decision, pay 1 food to buy 1 bonus point. The purchase rides the
/// standard `CardEffect::SpendResource` vocabulary (one option: pay 1 food,
/// gain 1 bonus point, `optional: true`), so the production dispatcher
/// (`card_events::worker::handle_spend_resource`) owns the whole exchange.
///
/// The boar condition is a use-time gate, not a play prerequisite: it is
/// enforced inside `handle_spend_resource`, keyed on this card's id and
/// delegating to `crate::d_well_and_truffle_ops::truffle_slicer_can_buy`.
/// The sibling `apply_truffle_slicer_purchase` helper is deliberately not
/// called: generic SpendResource resolution already pays the food and grants
/// the point atomically (`apply_resolved_spend_option`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "D039".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            // Playable only from round 8 onward.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumRound(8),
            },
            // Each wood accumulation space use (boar gate enforced by the
            // production handler) optionally buys 1 bonus point for 1 food.
            CardEffect::SpendResource {
                trigger: SpendResourceTrigger::AfterWorkerSpaces {
                    spaces: WOOD_ACCUMULATION_SPACES.to_vec(),
                    match_market_animal: false,
                },
                options: vec![SpendResourceOption {
                    costs: vec![(Good::Food, ResourceAmount::Fixed(1))],
                    gain_goods: vec![],
                    gain_animal: None,
                    gain_animals: Vec::new(),
                    gain_points: 1,
                    fence_cost: 0,
                }],
                optional: true,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, CardEffect, CardKind,
        CardRequirement, CardSet, PostPlayDestination, ResourceAmount, SpendResourceTrigger,
    };
    use crate::model::{Good, Player, Space};

    const CARD: &str = "D039";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D039.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D039.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d039_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 2, "D039 carries two effects");

        let prerequisite = definition.effects.first().expect("first effect");
        let CardEffect::Prerequisite { rule } = prerequisite else {
            panic!("D039 starts with its prerequisite: {prerequisite:?}");
        };
        assert_eq!(
            *rule,
            CardRequirement::MinimumRound(8),
            "playable only from round 8"
        );

        let purchase = definition.effects.get(1).expect("second effect");
        let CardEffect::SpendResource { trigger, options, optional } = purchase else {
            panic!("second effect is the purchase: {purchase:?}");
        };
        assert!(*optional, "the purchase must be optional");
        let SpendResourceTrigger::AfterWorkerSpaces {
            spaces,
            match_market_animal,
        } = trigger
        else {
            panic!("D039 triggers on wood accumulation spaces: {trigger:?}");
        };
        assert!(!*match_market_animal, "no market-animal matching");
        assert_eq!(
            *spaces,
            vec![Space::Forest, Space::Copse, Space::Grove],
            "wood accumulation spaces"
        );
        assert_eq!(options.len(), 1, "one purchase option");
        let option = options.first().expect("the purchase option");
        assert_eq!(
            option.costs,
            vec![(Good::Food, ResourceAmount::Fixed(1))],
            "pay 1 food"
        );
        assert!(option.gain_goods.is_empty(), "no goods granted");
        assert!(option.gain_animal.is_none(), "no animal granted");
        assert_eq!(option.gain_points, 1, "gain 1 bonus point");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D039 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "round_number", "params": { "min": 8 } }])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["forest", "copse", "grove"])
        );
        assert_eq!(
            effect["conditions"][1]["predicate"],
            "animal_count_at_least"
        );
        assert_eq!(effect["conditions"][1]["params"]["animal"], "boar");
        assert_eq!(effect["conditions"][1]["params"]["n"], 1);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(effect["steps"][0]["params"]["good"], "food");
        assert_eq!(effect["steps"][0]["params"]["amount"], 1);
        assert_eq!(effect["steps"][1]["operation"], "gain_points");
        assert_eq!(effect["steps"][1]["params"]["points"], 1);

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D039 contract");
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
        for required in ["D039-cost-prereq", "D039-wood-space-buy-point"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    // Issue #3048 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d039_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(), which verified_band_a_cards() chains:
    // the registered game set must therefore contain D039 at every count.
    #[test]
    fn d039_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D039 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play path ----------------

    /// Round-8 prerequisite plus the 1-wood cost, through `can_play`.
    #[test]
    fn d039_requires_round_8_and_one_wood_to_play() {
        let set = card_set_for_game(2, true);
        let def = set.definition(CARD).expect("D039 in the 2-player pool");
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Wood, 1);
        assert!(!can_play(&set, def, &player, 7, 0), "round-8 gate");
        assert!(can_play(&set, def, &player, 8, 0), "round 8 is legal");
        assert!(can_play(&set, def, &player, 14, 0), "round 14 is legal");
        let empty = Player::new(0, 0);
        assert!(!can_play(&set, def, &empty, 8, 0), "wood cost required");
    }

    /// The legacy play projection pays the wood and lands the card from
    /// round 8 onward; round 7 is refused before anything is paid.
    #[test]
    fn d039_play_lands_from_round_8_and_pays_one_wood() {
        let mut early = Player::new(0, 0);
        early.supply.set(Good::Wood, 1);
        assert!(play_d039(&mut early, 7).is_err(), "round 7 is early");
        assert!(early.played_cards.is_empty(), "no partial play");

        let mut on_time = Player::new(0, 0);
        on_time.supply.set(Good::Wood, 1);
        play_d039(&mut on_time, 8).expect("round-8 play");
        assert_eq!(on_time.supply.get(Good::Wood), 0, "the wood is paid");
        assert_eq!(on_time.played_cards, vec![CARD]);
    }

    fn play_d039(player: &mut Player, round: u8) -> Result<(), String> {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut hand = vec![CARD.to_string()];
        let kind = set.definition(CARD).expect("D039 in set").kind;
        play(&set, &mut hand, player, CARD, kind, round, 0)
    }

    // ---------------- the boar gate helpers ----------------

    /// The dedicated ops committed with the card (PR #3054) gate the offer:
    /// wood accumulation space use + >=1 boar + food in supply.
    #[test]
    fn d039_truffle_slicer_gate_helpers_follow_the_printed_text() {
        use crate::d_well_and_truffle_ops::{apply_truffle_slicer_purchase, truffle_slicer_can_buy};
        let mut owner = Player::new(0, 0);
        owner.supply.set(Good::Food, 1);

        assert!(truffle_slicer_can_buy(true, 1, &owner.supply), "ready");
        assert!(!truffle_slicer_can_buy(false, 1, &owner.supply), "space");
        assert!(!truffle_slicer_can_buy(true, 0, &owner.supply), "boar");
        let hungry = Player::new(0, 0);
        assert!(!truffle_slicer_can_buy(true, 1, &hungry.supply), "food");

        let bought = apply_truffle_slicer_purchase(true, 1, &mut owner.supply, true);
        assert_eq!(bought.unwrap(), 1, "one bonus point");
        assert_eq!(owner.supply.get(Good::Food), 0, "one food paid");

        let mut other = Player::new(0, 0);
        other.supply.set(Good::Food, 1);
        let declined = apply_truffle_slicer_purchase(true, 1, &mut other.supply, false);
        assert_eq!(declined.unwrap(), 0);
        assert_eq!(other.supply.get(Good::Food), 1, "declining is free");
        let no_boar = apply_truffle_slicer_purchase(true, 0, &mut other.supply, true);
        assert_eq!(no_boar.unwrap(), 0);
        assert_eq!(other.supply.get(Good::Food), 1, "no boar, no purchase");
    }
}
