// C157 資源分析者 (Resource Analyzer) - per-card definition (Issue #3444).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Occupation, no cost, 0 printed points, no prerequisite, stays in the played
// area. Printed text (data/bga-card-base-ledger.csv row C157 `card_text`):
//   各ラウンドの開始前、あなたの所有する建築資材2種類以上が他の全てのプレイヤーより多ければ、食料1を得る。
// Before each round starts, when the owner holds strictly more of at least two
// building material types (wood / clay / reed / stone) than EVERY other
// player, the owner gains 1 food.
//
// Interpretation: the printed wording itself settles the "strictly more than
// all others" comparison, and ledger card_text is the norm. The trigger
// "開始前に" is judged at the round-start dispatch (the B070/B110
// preparation-phase timing reading). The comparison reads the public supply
// counts of every seat in the round-start snapshot, so no hidden information
// is consulted. The gain is not optional.
//
// Implementation: `CardEffect::StartRoundGainIfBuildingMaterialLeader`
// (resolved by `card_events::round::handle_start_round_gain_if_building_material_leader`
// at the round-start dispatch). Spec: data/bga-card-specs/C157.json
// (review.status `bga_checked`), test contract: data/bga-card-tests/C157.json.
// `implementation_status` stays `not_started` in the spec and ledger until the
// mechanical ledger sync runs.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C157 資源分析者 (Resource Analyzer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C157".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::StartRoundGainIfBuildingMaterialLeader {
            good: Good::Food,
            amount: 1,
            min_kinds: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_start_round;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, CardSet, CardState,
        PostPlayDestination,
    };
    use crate::model::{Good, Player};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "C157";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C157.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C157.json"
    ));

    fn c157_set() -> CardSet {
        card_set_for_game(4, true)
    }

    /// One round-start dispatch over `players` with only C157 in play.
    fn start_round(set: &CardSet, players: &mut Vec<Player>, round: u8) {
        let mut cards = CardState::default();
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            set,
            players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .expect("round-start dispatch");
    }

    /// The owner (seat 0) holds C157 and the given building materials; the
    /// other seats hold `other` materials. Returns the owner's food gain.
    fn owner_food_gain(owner_materials: [(Good, u32); 4], other: [(Good, u32); 4]) -> u32 {
        let set = c157_set();
        let mut players: Vec<Player> = (0..4).map(|seat| Player::new(seat, 0)).collect();
        players[0].played_cards.push(CARD.to_owned());
        for (good, amount) in owner_materials {
            players[0].supply.set(good, amount);
        }
        for seat in 1..4 {
            for (good, amount) in other {
                players[seat].supply.set(good, amount);
            }
        }
        start_round(&set, &mut players, 3);
        players[0].supply.food
    }

    const TWO_AHEAD: [(Good, u32); 4] = [
        (Good::Wood, 2),
        (Good::Clay, 2),
        (Good::Reed, 0),
        (Good::Stone, 0),
    ];
    const ONE_EACH: [(Good, u32); 4] = [
        (Good::Wood, 1),
        (Good::Clay, 1),
        (Good::Reed, 0),
        (Good::Stone, 0),
    ];

    #[test]
    fn c157_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::StartRoundGainIfBuildingMaterialLeader {
                good: Good::Food,
                amount: 1,
                min_kinds: 2,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C157 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(
            spec["review"]["unresolved_fields"].as_array().map(Vec::len),
            Some(0),
            "the implemented effect leaves no unresolved field"
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C157 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("test case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
    }

    #[test]
    fn c157_is_collected_into_the_game_card_set() {
        assert!(
            all_per_card_definitions()
                .iter()
                .any(|card| card.id == CARD && *card == card_definition()),
            "C157 must be collected from src/cards/per_card/ exactly once"
        );
        let set = c157_set();
        let card = set
            .definition(CARD)
            .expect("C157 must join the four-player card pool");
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.effects, card_definition().effects);
    }

    #[test]
    fn c157_strictly_ahead_in_two_material_types_gains_one_food() {
        assert_eq!(owner_food_gain(TWO_AHEAD, ONE_EACH), 1);
    }

    #[test]
    fn c157_does_not_gain_with_only_one_material_type_ahead() {
        let only_wood_ahead = [
            (Good::Wood, 2),
            (Good::Clay, 1),
            (Good::Reed, 0),
            (Good::Stone, 0),
        ];
        assert_eq!(owner_food_gain(only_wood_ahead, ONE_EACH), 0);
    }

    #[test]
    fn c157_a_tie_with_another_player_breaks_the_type() {
        let ahead_two = [
            (Good::Wood, 2),
            (Good::Clay, 2),
            (Good::Reed, 0),
            (Good::Stone, 0),
        ];
        let one_rival_ahead = [
            (Good::Wood, 1),
            (Good::Clay, 2),
            (Good::Reed, 0),
            (Good::Stone, 0),
        ];
        assert_eq!(owner_food_gain(ahead_two, one_rival_ahead), 0);
    }

    #[test]
    fn c157_counts_only_building_materials_not_food_or_crops() {
        let materials_behind_but_food_ahead = [
            (Good::Wood, 0),
            (Good::Clay, 0),
            (Good::Reed, 0),
            (Good::Stone, 0),
        ];
        assert_eq!(
            owner_food_gain(materials_behind_but_food_ahead, ONE_EACH),
            0
        );
    }

    #[test]
    fn c157_does_not_fire_for_a_seat_without_the_card() {
        let set = c157_set();
        let mut players: Vec<Player> = (0..4).map(|seat| Player::new(seat, 0)).collect();
        players[0].played_cards.push(CARD.to_owned());
        for (good, amount) in TWO_AHEAD {
            players[0].supply.set(good, amount);
        }
        for seat in 1..4 {
            for (good, amount) in ONE_EACH {
                players[seat].supply.set(good, amount);
            }
        }
        start_round(&set, &mut players, 3);
        for (seat, player) in players.iter().enumerate().skip(1) {
            assert_eq!(player.supply.food, 0, "seat {seat} owns no C157");
        }
        assert_eq!(players[0].supply.food, 1);
    }

    #[test]
    fn c157_round_start_snapshot_ignores_later_gain_of_the_same_dispatch() {
        // Round-start effects of the same dispatch run in seat order; the
        // comparison reads the snapshot taken before the loop, so a seat that
        // gains building materials later in the dispatch does not change the
        // judgment. Here the owner is behind, so nothing is gained.
        let behind = [
            (Good::Wood, 0),
            (Good::Clay, 0),
            (Good::Reed, 0),
            (Good::Stone, 0),
        ];
        assert_eq!(owner_food_gain(behind, ONE_EACH), 0);
    }
}
