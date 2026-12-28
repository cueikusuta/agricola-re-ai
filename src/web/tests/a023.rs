use super::*;

#[test]
fn a023_web_offer_includes_major_and_minor_choices_and_maps_the_minor_index() {
    use std::collections::BTreeMap;

    let cost = BTreeMap::from([(crate::model::Good::Stone, 1)]);
    let offer = ConstructionOffer::StoneCompany {
        majors: vec![crate::pending::ImprovementOption {
            index: 0,
            improvement_id: "Well".to_owned(),
            cost: cost.clone(),
            costs_stone: true,
        }],
        minors: vec![crate::pending::MinorImprovementOption {
            card_id: "A023_TEST_STONE_MINOR".to_owned(),
            cost,
        }],
    };
    let decision = offer.decision(23);
    assert_eq!(decision["type"], "a023_improvement_action");
    assert_eq!(decision["options"].as_array().unwrap().len(), 2);
    assert_eq!(decision["options"][0]["kind"], "major");
    assert_eq!(decision["options"][1]["kind"], "minor");
    assert_eq!(
        offer.resolve(
            &json!({"decision_id":23,"kind":"minor","id":"A023_TEST_STONE_MINOR"}),
            23,
        ),
        Ok(PendingResolution::ImprovementAction {
            improvement_index: 1
        })
    );
    assert!(offer
        .resolve(
            &json!({"decision_id":23,"kind":"minor","id":"NOT_OFFERED"}),
            23,
        )
        .is_err());
}
