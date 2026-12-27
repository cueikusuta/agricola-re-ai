//! E078 手品 (Sleight of Hand) activation-condition verification (Issue #3328).
//!
//! Authoritative printed text (`data/bga-card-base-ledger.csv`, `card_text`):
//! 「このカードを出したとき、すぐに建築資材4つまでを別の建築資材に換えてもよい。」
//! Prerequisite: 職業3 (at least 3 played occupations); cost: none; 0 printed
//! points. Cross-checked against `data/bga-card-specs/E078.json` and the
//! `data/bga-card-tests/E078.json` contract (`E078-exchange-4`,
//! `E078-exchange-partial`). The ledger status column is intentionally left
//! untouched — machine sync owns it.

use agricola_re_ai::cards::{
    can_play, verified_band_e_cards, CardEffect, CardKind, CardRequirement, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::model::{Good, Player, Supply};
use agricola_re_ai::on_play_immediate_batch_ops::{
    apply_e078_sleight_of_hand, ImmediateOnPlayKind,
};
use agricola_re_ai::on_play_immediate_ops::{
    apply_sleight_of_hand_exchange, BuildingResourceExchangeError, SLEIGHT_OF_HAND_MAX_EXCHANGE,
    SLEIGHT_OF_HAND_MIN_OCCUPATIONS,
};

const ID: &str = "E078";
const LEDGER: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/data/bga-card-base-ledger.csv"
));
const SPEC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/data/bga-card-specs/E078.json"
));
const CONTRACT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/data/bga-card-tests/E078.json"
));
const LEDGER_PREFIX: &str =
    "E078,E,minor_improvement,手品,Sleight of Hand,minor_improvement,none,none,職業3,0,";
const CARD_TEXT: &str =
    "このカードを出したとき、すぐに建築資材4つまでを別の建築資材に換えてもよい。";

fn e078_row() -> &'static str {
    LEDGER
        .lines()
        .find(|line| line.starts_with("E078,E,minor_improvement,"))
        .expect("E078 must be present in the ledger")
}

fn e078_set() -> CardSet {
    CardSet {
        definitions: verified_band_e_cards(),
    }
}

/// E078's definition and both exchange helpers agree with the printed
/// activation condition, target range and cost from the ledger / spec /
/// contract.
#[test]
fn e078_definition_matches_ledger_spec_and_contract() {
    let row = e078_row();
    assert!(row.starts_with(LEDGER_PREFIX));
    assert!(row.ends_with(CARD_TEXT));

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E078 spec JSON");
    assert_eq!(spec["card_id"], ID);
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(
        spec["play"]["prerequisites"],
        serde_json::json!([{"predicate": "occupation_count", "params": {"n": 3}}])
    );
    assert_eq!(spec["effects"][0]["trigger"], "on_play");
    assert_eq!(spec["effects"][0]["optional"], true);
    assert_eq!(spec["effects"][0]["steps"][0]["params"]["up_to"], 4);
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["mode"],
        "equal_number_any_to_any"
    );
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["goods"],
        serde_json::json!(["wood", "clay", "reed", "stone"])
    );

    let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("E078 contract JSON");
    assert_eq!(contract["card_id"], ID);
    assert_eq!(contract["cases"][0]["id"], "E078-exchange-4");
    assert_eq!(
        contract["cases"][0]["expected"],
        serde_json::json!({"wood": 0, "clay": 4})
    );
    assert_eq!(contract["cases"][1]["id"], "E078-exchange-partial");
    assert_eq!(
        contract["cases"][1]["expected"],
        serde_json::json!({"reed": 2, "stone": 1, "wood": 0})
    );

    assert_eq!(SLEIGHT_OF_HAND_MIN_OCCUPATIONS, 3);
    assert_eq!(SLEIGHT_OF_HAND_MAX_EXCHANGE, 4);

    let set = e078_set();
    let card = set.definition(ID).expect("E078 must be defined");
    assert_eq!(card.id, ID);
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.use_limit, None);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3),
            },
            CardEffect::OnPlayImmediateAction {
                kind: ImmediateOnPlayKind::E078SleightOfHand,
            },
        ]
    );
}

/// The 3-occupation activation gate blocks play below 3 occupations and is
/// free of any resource cost once satisfied (including with an empty supply).
#[test]
fn e078_play_requires_three_occupations_and_costs_nothing() {
    let set = e078_set();
    let card = set.definition(ID).expect("E078 must be defined");
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|def| def.kind == CardKind::Occupation)
        .take(3)
        .map(|def| def.id.clone())
        .collect();
    assert_eq!(occupations.len(), 3);

    let mut player = Player::new(0, 0);
    for count in 0..3 {
        player.played_cards = occupations[..count].to_vec();
        assert!(
            !can_play(&set, card, &player, 1, 0),
            "E078 must not be playable with {count} occupations"
        );
    }
    player.played_cards = occupations;
    assert!(
        can_play(&set, card, &player, 1, 0),
        "E078 must be playable with 3 occupations and no resources"
    );
}

/// Representative activation scenarios from the contract (4-resource full
/// swap and partial swap) plus rejection of non-building goods, over-limit
/// exchanges, unequal totals and insufficient supply, on both E078 helpers.
#[test]
fn e078_exchange_enforces_activation_gate_range_and_atomicity() {
    // Activation gate: 2 occupations cannot activate either helper.
    let mut premature = Supply::default();
    premature.set(Good::Wood, 4);
    assert_eq!(
        apply_sleight_of_hand_exchange(&mut premature, 2, &[(Good::Wood, 4)], &[(Good::Clay, 4)]),
        Err(BuildingResourceExchangeError::PrerequisiteNotMet {
            required_occupations: 3,
            actual_occupations: 2,
        })
    );
    assert_eq!(premature.get(Good::Wood), 4);

    let mut premature_player = Player::new(0, 0);
    premature_player.supply.set(Good::Wood, 4);
    assert_eq!(
        apply_e078_sleight_of_hand(&mut premature_player, 2, &[(Good::Wood, Good::Clay)], 4),
        Err("E078 requires at least 3 played occupations (has 2)".to_owned())
    );
    assert_eq!(premature_player.supply.get(Good::Wood), 4);

    // E078-exchange-4: 4 wood -> 4 clay.
    let mut supply = Supply::default();
    supply.set(Good::Wood, 4);
    assert_eq!(
        apply_sleight_of_hand_exchange(&mut supply, 3, &[(Good::Wood, 4)], &[(Good::Clay, 4)]),
        Ok(4)
    );
    assert_eq!(supply.get(Good::Wood), 0);
    assert_eq!(supply.get(Good::Clay), 4);

    // E078-exchange-partial: 2 wood -> 2 reed; untouched stone stays.
    let mut supply = Supply::default();
    supply.set(Good::Wood, 2);
    supply.set(Good::Stone, 1);
    assert_eq!(
        apply_sleight_of_hand_exchange(&mut supply, 3, &[(Good::Wood, 2)], &[(Good::Reed, 2)]),
        Ok(2)
    );
    assert_eq!(supply.get(Good::Wood), 0);
    assert_eq!(supply.get(Good::Reed), 2);
    assert_eq!(supply.get(Good::Stone), 1);

    // Only the four building resources, at most 4, equal totals, atomic.
    let mut supply = Supply::default();
    supply.set(Good::Wood, 3);
    assert_eq!(
        apply_sleight_of_hand_exchange(&mut supply, 3, &[(Good::Food, 1)], &[(Good::Stone, 1)]),
        Err(BuildingResourceExchangeError::NonBuildingResource(
            Good::Food
        ))
    );
    assert_eq!(
        apply_sleight_of_hand_exchange(&mut supply, 3, &[(Good::Wood, 2)], &[(Good::Stone, 1)]),
        Err(BuildingResourceExchangeError::MismatchedTotals {
            given: 2,
            received: 1,
        })
    );
    assert_eq!(
        apply_sleight_of_hand_exchange(
            &mut supply,
            3,
            &[(Good::Wood, 2), (Good::Wood, 3)],
            &[(Good::Stone, 5)],
        ),
        Err(BuildingResourceExchangeError::ExceedsLimit {
            requested: 5,
            max: 4,
        })
    );
    assert_eq!(
        apply_sleight_of_hand_exchange(
            &mut supply,
            3,
            &[(Good::Wood, 2), (Good::Wood, 2)],
            &[(Good::Stone, 4)],
        ),
        Err(BuildingResourceExchangeError::InsufficientSupply {
            good: Good::Wood,
            required: 4,
            available: 3,
        })
    );
    assert_eq!(supply.get(Good::Wood), 3);
    assert_eq!(supply.get(Good::Stone), 0);

    // The batch helper applies the same 3-occupation gate and distinct-type rule.
    let mut player = Player::new(0, 0);
    player.supply.set(Good::Wood, 2);
    assert_eq!(
        apply_e078_sleight_of_hand(&mut player, 3, &[(Good::Wood, Good::Food)], 4),
        Err("E078 requires distinct building resources".to_owned())
    );
    assert_eq!(
        apply_e078_sleight_of_hand(
            &mut player,
            3,
            &[
                (Good::Wood, Good::Stone),
                (Good::Wood, Good::Clay),
                (Good::Wood, Good::Reed),
                (Good::Wood, Good::Stone),
                (Good::Wood, Good::Clay),
            ],
            4,
        ),
        Err("E078 allows at most 4 exchanges".to_owned())
    );
    assert_eq!(player.supply.get(Good::Wood), 2);
    assert_eq!(
        apply_e078_sleight_of_hand(
            &mut player,
            3,
            &[(Good::Wood, Good::Stone), (Good::Wood, Good::Clay)],
            4,
        ),
        Ok(2)
    );
    assert_eq!(player.supply.get(Good::Wood), 0);
    assert_eq!(player.supply.get(Good::Stone), 1);
    assert_eq!(player.supply.get(Good::Clay), 1);
}
