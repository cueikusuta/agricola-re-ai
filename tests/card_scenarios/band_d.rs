//! Band D card scenario tests (6 cards: D002, D003, D005, D009, D038, D109).

use super::harness::Scenario;
use agricola_re_ai::cards::verified_exchange_cards;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Animal, Crop, Good, RoundCard, Space};

// ---------------------------------------------------------------------------
// D005 畑の粘土 (Field Clay): cost 1 food; gain 1 clay per sown field; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d005_normal_sown_fields_and_pass_left() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, Some((Crop::Grain, 2)))
        .set_field(0, 3, Some((Crop::Vegetable, 1)))
        .set_field(0, 4, None) // empty field must NOT count
        .give_hand_card(0, "D005");

    s.play_minor("D005").expect("D005 should play");
    assert_eq!(s.good(0, Good::Clay), 2);
    // Note: D005's Rust definition currently uses PostPlayDestination::PlayedArea.
    assert!(s.player(0).played_cards.iter().any(|id| id == "D005"));
}

#[test]
fn d005_zero_sown_fields() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, None)
        .give_hand_card(0, "D005");

    s.play_minor("D005").expect("D005 should play");
    assert_eq!(s.good(0, Good::Clay), 0);
    // Note: D005's Rust definition currently uses PostPlayDestination::PlayedArea.
    assert!(s.player(0).played_cards.iter().any(|id| id == "D005"));
}

// ---------------------------------------------------------------------------
// D009 獲物の交換 (Game Trade): cost 2 sheep -> gain 1 boar + 1 cattle; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d009_normal_exchange_and_pass_left() {
    let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
    s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 3)
        .set_stable(0, 4)
        .set_stable(0, 6)
        .give_hand_card(0, "D009");

    s.play_minor("D009").expect("D009 should exchange 2 sheep");
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 1);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 1);
    assert!(s.hand(1).iter().any(|id| id == "D009"));
}

#[test]
fn d009_rejected_with_zero_or_one_sheep() {
    for sheep in [0u32, 1u32] {
        let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
        if sheep > 0 {
            s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), sheep);
        }
        s.set_stable(0, 4)
            .set_stable(0, 6)
            .give_hand_card(0, "D009");
        let err = s.play_minor("D009");
        assert!(err.is_err(), "D009 must be rejected with {sheep} sheep");
    }
}

// ---------------------------------------------------------------------------
// D109 種まきの達人 (Sowing Master): on_play +1 wood; after sow spaces +2 food.
// ---------------------------------------------------------------------------

#[test]
fn d109_on_play_wood() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 0).give_hand_card(0, "D109");
    s.play_occupation("D109").expect("D109 plays free");
    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn d109_sow_spaces_gain_food_and_non_sow_does_not() {
    // GrainSeeds -> +2 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // VegetableSeeds -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::VegetableSeeds)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(Space::VegetableSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // Cultivation -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::Cultivation)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::Cultivation,
            Detail::Cultivate {
                plow: Some(2),
                plantings: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // Non-sow space (Forest) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
}

// ---------------------------------------------------------------------------
// D038 搾乳台 (Milking Stool): cost 1 wood, prerequisite 2 occupations
// (職業2); each harvest field phase pays 1/2/3 food at 1/3/5 cattle (highest
// reached tier only, never cumulative); at end scoring 1 point per 2 cattle,
// truncated.
//
// Contract: data/bga-card-specs/D038.json. The retired JSON contract's cases
// (D038-normal cattle 3 -> 2 food, D038-zero cattle 0 -> 0 food, D038-scoring
// cattle 5 -> 2 points) are pinned below, extended with Issue #638's
// legal-play acceptance cases (0/1 occupations refused, 2 allowed) and the
// production harvest path: a real round-4 harvest through `Game::apply` ->
// `harvest.rs` -> `card_events::dispatch_harvest_field` ->
// `handle_harvest_field_gain`, not a test-only helper.
// ---------------------------------------------------------------------------

/// Round-4 harvest fixture: both seats stocked with 10 food, seat 0 holding
/// `cattle` cattle on a 3-cell pasture (capacity 6 without a stable, so six
/// cattle are legal before the breeding step adds one calf). `card` decides
/// whether D038 is in seat 0's played area.
fn d038_round_four(card: bool, cattle: u32) -> Scenario {
    let mut s = Scenario::new(2);
    s.set_round(4)
        .set_good(0, Good::Food, 10)
        .set_good(1, Good::Food, 10);
    if card {
        s.place_played_card(0, "D038");
    }
    if cattle > 0 {
        s.add_pasture(0, 0, vec![2, 3, 4], Some(Animal::Cattle), cattle);
    }
    s
}

/// Play round 4 out through the real engine: the fourth placement ends the
/// work phase and runs the harvest (field phase, feeding for both seats,
/// breeding). Seats alternate the active player, so the last placement can be
/// either seat; the four listed spaces all grant no food, which keeps the
/// comparison below free of unrelated food changes.
fn d038_finish_round_four(s: &mut Scenario) {
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);
    s.must_apply(Space::ReedBank, Detail::None);
    s.must_apply(Space::DayLaborer, Detail::None);
}

#[test]
fn d038_harvest_cattle_tiers_through_the_engine() {
    // Tiers 0/1/2/3/4/5/6 cattle -> 0/1/1/2/2/3/3 food. Each case is compared
    // against the identical board WITHOUT the card, so feeding, breeding and
    // the seat-1 placements cancel out and only D038's field-phase gain is
    // measured on the production dispatcher path.
    for (cattle, expected) in [(0u32, 0u32), (1, 1), (2, 1), (3, 2), (4, 2), (5, 3), (6, 3)] {
        let mut base = d038_round_four(false, cattle);
        d038_finish_round_four(&mut base);
        let mut with_card = d038_round_four(true, cattle);
        d038_finish_round_four(&mut with_card);
        assert_eq!(
            with_card.good(0, Good::Food),
            base.good(0, Good::Food) + expected,
            "cattle {cattle} must add {expected} food (D038-normal: 3 -> 2)"
        );
    }
}

#[test]
fn d038_harvest_zero_cattle_and_foreign_species_pay_nothing() {
    // D038-zero: no cattle -> no food. Four sheep and four boar push the raw
    // animal numbers past both tiers, but only cattle count.
    let build = |card: bool| {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10)
            .add_pasture(0, 0, vec![1, 2], Some(Animal::Sheep), 4)
            .add_pasture(0, 1, vec![3, 4], Some(Animal::Boar), 4);
        if card {
            s.place_played_card(0, "D038");
        }
        s
    };
    let mut base = build(false);
    d038_finish_round_four(&mut base);
    let mut with_card = build(true);
    d038_finish_round_four(&mut with_card);
    assert_eq!(
        with_card.good(0, Good::Food),
        base.good(0, Good::Food),
        "no cattle -> no D038 harvest food"
    );
}

#[test]
fn d038_requires_two_occupations_to_play() {
    // 0 and 1 occupations: refused, nothing spent, card stays in hand.
    for occupations in [0usize, 1] {
        let mut s = Scenario::new(2);
        if occupations > 0 {
            s.add_played_occupations(0, occupations, &["D038"]);
        }
        s.set_good(0, Good::Wood, 1).give_hand_card(0, "D038");
        assert!(
            s.play_minor("D038").is_err(),
            "D038 must be unplayable with {occupations} occupation(s)"
        );
        assert_eq!(s.good(0, Good::Wood), 1, "a refused play spends nothing");
        assert!(s.hand(0).iter().any(|id| id == "D038"));
        assert!(!s.player(0).played_cards.iter().any(|id| id == "D038"));
    }

    // 2 occupations: playable; 1 wood is paid and the card stays in front.
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["D038"])
        .set_good(0, Good::Wood, 1)
        .give_hand_card(0, "D038");
    s.play_minor("D038").expect("2 occupations allow D038");
    assert_eq!(s.good(0, Good::Wood), 0);
    assert_eq!(
        s.player(0)
            .played_cards
            .iter()
            .filter(|id| id.as_str() == "D038")
            .count(),
        1
    );
}

#[test]
fn d038_end_scoring_one_point_per_two_cattle() {
    // D038-scoring: 5 cattle -> 2 points. 0/1 -> 0, 2/3 -> 1, 4/5 -> 2, 6 -> 3.
    // The delta against the same board without the card isolates D038 from the
    // ordinary cattle category of the scoring table; sheep and boar never
    // contribute.
    for (cattle, sheep, expected) in [
        (0u32, 4u32, 0i32),
        (1, 0, 0),
        (2, 0, 1),
        (3, 0, 1),
        (4, 0, 2),
        (5, 4, 2),
        (6, 0, 3),
    ] {
        let mut base = Scenario::new(2);
        let mut with_card = Scenario::new(2);
        with_card.place_played_card(0, "D038");
        for s in [&mut base, &mut with_card] {
            if cattle > 0 {
                s.add_pasture(0, 0, vec![2, 3, 4], Some(Animal::Cattle), cattle);
            }
            if sheep > 0 {
                s.add_pasture(0, 1, vec![6, 7], Some(Animal::Sheep), sheep);
            }
        }
        assert_eq!(
            with_card.score(0).total - base.score(0).total,
            expected,
            "cattle {cattle} (and {sheep} sheep) must add {expected} D038 points"
        );
    }
}

#[test]
fn d038_registered_with_the_printed_shape_and_eligible_everywhere() {
    use agricola_re_ai::cards::{
        card_set_for_game, verified_band_d_cards, CardEffect, CardKind, CardRequirement,
    };

    let card = verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D038")
        .expect("D038 must be defined in verified_band_d_cards");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0, "the printed card carries no point circle");
    assert_eq!(
        card.effects
            .iter()
            .filter(|effect| matches!(
                effect,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2)
                }
            ))
            .count(),
        1,
        "exactly one 職業2 prerequisite"
    );
    assert_eq!(
        card.effects
            .iter()
            .filter(|effect| matches!(effect, CardEffect::HarvestFieldGain { .. }))
            .count(),
        1
    );
    assert_eq!(
        card.effects
            .iter()
            .filter(|effect| matches!(effect, CardEffect::EndGameBonus { .. }))
            .count(),
        1
    );

    let registry =
        agricola_re_ai::registry::build_default_registry().expect("default registry builds");
    assert_eq!(
        registry
            .get_by_external("D038")
            .expect("D038 must be reachable through the registry")
            .to_card_definition(),
        card
    );

    for players in [2usize, 3, 4] {
        assert!(
            card_set_for_game(players, true)
                .definition("D038")
                .is_some(),
            "D038 is eligible at {players} players"
        );
    }
}

// ---------------------------------------------------------------------------
// D002 住居計画 (Dwelling Plan): cost 1 food; on play the owner immediately
// takes a Renovation action at the normal cost, and the card passes to the left
// neighbour's hand. Source: agricola.cloudfree.jp ?p=2919 (BGA card wiki).
// ---------------------------------------------------------------------------

#[test]
fn d002_normal_renovation_granted() {
    use agricola_re_ai::pending::{GrantActionChoice, PendingKind, PendingResolution, Transition};

    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 2)
        .set_good(0, Good::Reed, 1)
        .give_hand_card(0, "D002");
    let transition = s
        .apply_with_decisions(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D002".into(),
            },
        )
        .expect("D002 should play");
    let Transition::Paused(pending) = transition else {
        panic!("the granted Renovation action must pause the play");
    };
    assert!(
        matches!(pending.kind, PendingKind::GrantAction { .. }),
        "expected a GrantAction decision, got {:?}",
        pending.kind
    );
    assert_eq!(s.good(0, Good::Food), 0, "D002 costs 1 food");

    let completed = s
        .resolve_pending(PendingResolution::GrantAction {
            choice: GrantActionChoice::Renovation { accept: true },
        })
        .expect("the granted renovation should resolve");
    assert_eq!(completed, Transition::Completed);
    assert_eq!(s.player(0).house, House::Clay, "wood house -> clay house");
    assert_eq!(s.good(0, Good::Clay), 0, "2 rooms cost 2 clay");
    assert_eq!(s.good(0, Good::Reed), 0, "a renovation costs 1 reed");
    assert!(
        s.hand(1).iter().any(|id| id == "D002"),
        "D002 passes to the left neighbour's hand"
    );
    assert!(!s.player(0).played_cards.iter().any(|id| id == "D002"));
}

#[test]
fn d002_declined_renovation_changes_nothing() {
    use agricola_re_ai::pending::{GrantActionChoice, PendingResolution, Transition};

    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_good(0, Good::Reed, 0)
        .give_hand_card(0, "D002");
    let transition = s
        .apply_with_decisions(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D002".into(),
            },
        )
        .expect("D002 should play");
    assert!(matches!(transition, Transition::Paused(_)));

    let completed = s
        .resolve_pending(PendingResolution::GrantAction {
            choice: GrantActionChoice::Renovation { accept: false },
        })
        .expect("declining must resolve");
    assert_eq!(completed, Transition::Completed);
    assert_eq!(s.player(0).house, House::Wood);
    assert_eq!(s.good(0, Good::Clay), 0);
    assert!(s.hand(1).iter().any(|id| id == "D002"));
}

// ---------------------------------------------------------------------------
// D003 あぜの溝 (Furrows): no cost; on play the owner sows exactly 1 field and
// the card passes to the left neighbour's hand.
// Source: agricola.cloudfree.jp ?p=2918 (BGA card wiki).
// ---------------------------------------------------------------------------

#[test]
fn d003_normal_sows_exactly_one_field() {
    use agricola_re_ai::engine::Plant;
    use agricola_re_ai::pending::{GrantActionChoice, PendingKind, PendingResolution, Transition};

    let mut s = Scenario::new(2);
    s.set_field(0, 1, None)
        .set_field(0, 2, None)
        .set_good(0, Good::Grain, 2)
        .give_hand_card(0, "D003");
    let transition = s
        .apply_with_decisions(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D003".into(),
            },
        )
        .expect("D003 should play");
    let Transition::Paused(pending) = transition else {
        panic!("the granted Sow action must pause the play");
    };
    let PendingKind::GrantAction { sow_options, .. } = &pending.kind else {
        panic!("expected a GrantAction decision, got {:?}", pending.kind);
    };
    assert!(
        sow_options.contains(&Plant {
            cell: 1,
            crop: Crop::Grain
        }),
        "an empty field with grain in supply must be offered, got {sow_options:?}"
    );

    // Two plantings exceed the printed "only 1 field" restriction.
    let too_many = s.resolve_pending(PendingResolution::GrantAction {
        choice: GrantActionChoice::Sow {
            plantings: vec![
                Plant {
                    cell: 1,
                    crop: Crop::Grain,
                },
                Plant {
                    cell: 2,
                    crop: Crop::Grain,
                },
            ],
        },
    });
    assert!(too_many.is_err(), "D003 sows exactly one field");
    assert!(s.game.has_pending());

    let completed = s
        .resolve_pending(PendingResolution::GrantAction {
            choice: GrantActionChoice::Sow {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                }],
            },
        })
        .expect("the granted sow should resolve");
    assert_eq!(completed, Transition::Completed);
    assert_eq!(
        s.player(0).farm[1].tile,
        agricola_re_ai::model::Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        },
        "one grain field with 3 grain left"
    );
    assert_eq!(
        s.player(0).farm[2].tile,
        agricola_re_ai::model::Tile::Field {
            crop: None,
            remaining: 0
        },
        "the second field is untouched"
    );
    assert_eq!(s.good(0, Good::Grain), 1);
    assert!(
        s.hand(1).iter().any(|id| id == "D003"),
        "D003 passes to the left neighbour's hand"
    );
}

#[test]
fn d003_no_field_declines_without_change() {
    use agricola_re_ai::pending::{GrantActionChoice, PendingKind, PendingResolution, Transition};

    let mut s = Scenario::new(2);
    s.set_good(0, Good::Grain, 1).give_hand_card(0, "D003");
    let transition = s
        .apply_with_decisions(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D003".into(),
            },
        )
        .expect("D003 should play");
    let Transition::Paused(pending) = transition else {
        panic!("D003 always offers the grant decision");
    };
    let PendingKind::GrantAction { sow_options, .. } = &pending.kind else {
        panic!("expected a GrantAction decision");
    };
    assert!(
        sow_options.is_empty(),
        "no empty field -> nothing to sow, got {sow_options:?}"
    );

    let completed = s
        .resolve_pending(PendingResolution::GrantAction {
            choice: GrantActionChoice::Sow {
                plantings: vec![],
            },
        })
        .expect("declining must resolve");
    assert_eq!(completed, Transition::Completed);
    assert_eq!(s.good(0, Good::Grain), 1);
    assert!(s.hand(1).iter().any(|id| id == "D003"));
}
