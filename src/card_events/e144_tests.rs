//! E144 Wares Salesman unit tests (PR #953 port): the printed converter
//! matrix, major-improvement materials, the C054 fence exception, and the
//! typed-effect scan. End-to-end play/build coverage lives in the engine
//! pending-resume test (`e144_pending_postwork_continuation_resolves_once_and_replays`).

use super::*;
use crate::cards::{CardDefinition, CardKind};

#[test]
fn e144_printed_converter_matrix_matches_the_audited_list() {
    let expected = vec![
        ("A034", vec![Good::Wood]),
        ("A040", vec![Good::Clay]),
        ("A048", vec![Good::Wood]),
        ("A056", vec![Good::Wood]),
        ("A108", vec![Good::Wood]),
        ("A138", vec![Good::Wood]),
        ("A159", vec![Good::Wood]),
        ("B042", vec![Good::Wood]),
        ("B053", vec![Good::Wood, Good::Stone]),
        ("B109", vec![Good::Wood]),
        ("C055", vec![Good::Wood, Good::Clay, Good::Stone]),
        ("C139", vec![Good::Reed]),
        ("C153", vec![Good::Wood]),
        ("D046", vec![Good::Reed]),
        ("D060", vec![Good::Clay]),
        ("D107", vec![Good::Clay]),
        ("D108", vec![Good::Stone]),
        ("D133", vec![Good::Wood]),
        ("D155", vec![Good::Wood]),
        ("E039", vec![Good::Clay]),
        (
            "E054",
            vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone],
        ),
        (
            "E106",
            vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone],
        ),
        ("E109", vec![Good::Reed]),
        ("E153", vec![Good::Stone]),
    ];
    let ids = E144_PRINTED_CONVERTERS
        .iter()
        .map(|(id, _)| *id)
        .collect::<BTreeSet<_>>();
    assert_eq!(E144_PRINTED_CONVERTERS.len(), 24);
    assert_eq!(ids.len(), expected.len(), "candidate IDs must be unique");

    for (id, materials) in expected {
        let card = CardDefinition {
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
        };
        assert_eq!(wares_salesman_materials(&card), materials, "{id}");
    }
}

#[test]
fn e144_major_improvement_converter_materials_are_exact() {
    assert_eq!(
        major_improvement_food_conversion_material(crate::model::Improvement::Joinery),
        Some(Good::Wood)
    );
    assert_eq!(
        major_improvement_food_conversion_material(crate::model::Improvement::Pottery),
        Some(Good::Clay)
    );
    assert_eq!(
        major_improvement_food_conversion_material(crate::model::Improvement::Basketry),
        Some(Good::Reed)
    );
    assert_eq!(
        major_improvement_food_conversion_material(crate::model::Improvement::ClayOven),
        None
    );
}

#[test]
fn e144_c054_legacy_wood_approximation_is_not_a_converter() {
    let card = CardDefinition {
        id: "C054".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HarvestFeedingOptionalExchange {
            options: vec![crate::cards::FeedingExchangeOption {
                give: vec![(Good::Grain, 1), (Good::Wood, 1)],
                take_field_grain: false,
                receive_food: 5,
                receive_points: 0,
                receive_animal: false,
            }],
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    assert!(wares_salesman_materials(&card).is_empty());
}

#[test]
fn e144_typed_exchange_scan_recognizes_custom_material_to_food_effect() {
    let card = CardDefinition {
        id: "CUSTOM-MATERIAL-FOOD".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayExchangeGain {
            give: Good::Stone,
            give_amount: 1,
            receive: Good::Food,
            receive_amount: 2,
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    assert_eq!(wares_salesman_materials(&card), vec![Good::Stone]);
}

#[test]
fn e144_scheduled_food_effect_requires_a_building_material_payment() {
    let card = CardDefinition {
        id: "CUSTOM-SCHEDULED-FOOD".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerPayToScheduleFood {
            space: Space::Fishing,
            pay_good: Good::Stone,
            pay_amount: 1,
            rounds: 2,
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    assert_eq!(wares_salesman_materials(&card), vec![Good::Stone]);
}
