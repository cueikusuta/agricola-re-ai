//! Band D card scenario tests (4 cards: D005, D009, D038, D109).

use super::harness::Scenario;
use agricola_re_ai::cards::verified_exchange_cards;
use agricola_re_ai::engine::{Detail, Plant};
use agricola_re_ai::model::{Animal, Crop, Good, RoundCard, Space};
use agricola_re_ai::pending::PendingDecision;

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
    // Printed: the card is handed to the left neighbour (player 1 in a 2p game).
    assert!(s.hand(1).iter().any(|id| id == "D005"));
    assert!(!s.player(0).played_cards.iter().any(|id| id == "D005"));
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
    assert!(s.hand(1).iter().any(|id| id == "D005"));
    assert!(!s.player(0).played_cards.iter().any(|id| id == "D005"));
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
    // GrainUtilization (sow action space) -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Grain, 1)
            .set_field(0, 2, None);
        s.must_apply(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // Cultivation (plow/sow action space) -> +2 food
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
    // GrainSeeds (take-only, no sow action; PR #1057) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
    // VegetableSeeds (take-only, no sow action; PR #1057) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::VegetableSeeds)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(Space::VegetableSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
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
// D048 市民のはりぼて (Civic Facade): minor improvement, cost 1 clay, printed
// prerequisite 3 rooms, 0 printed points.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, sourced from
// agricola.cloudfree.jp ?p=2873): 「各ラウンドの開始前に、手札の進歩よりも
// 職業のほうが多ければ、食料1を得る。」 Before each round starts, gain 1 food
// when the HAND holds more occupations than minor improvements. The ledger
// prints no pass-left clause, so the card stays with its owner.
// ---------------------------------------------------------------------------

/// Drive the real round-start dispatcher with a D048 holder at seat 0 and a
/// hand holding `occupations` occupations and `improvements` minor
/// improvements. Returns player 0's food and the resulting pending decision.
fn d048_round_start(occupations: usize, improvements: usize) -> (u32, Option<PendingDecision>) {
    use agricola_re_ai::card_events::dispatch_start_round;
    use agricola_re_ai::cards::{CardSet, CardState};
    use agricola_re_ai::model::Player;
    let set = CardSet {
        definitions: agricola_re_ai::cards::verified_band_d_cards(),
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("D048".into());
    // Real card ids from the round-start pool, classified by `CardKind` exactly
    // like a dealt hand (fabricated ids would be counted for neither side).
    let occupation_ids: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == agricola_re_ai::cards::CardKind::Occupation)
        .map(|card| card.id.clone())
        .cycle()
        .take(occupations)
        .collect();
    let improvement_ids: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == agricola_re_ai::cards::CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .cycle()
        .take(improvements)
        .collect();
    assert_eq!(occupation_ids.len(), occupations);
    assert_eq!(improvement_ids.len(), improvements);
    let mut hand = occupation_ids;
    hand.extend(improvement_ids);
    // `CardState::default()` has no seats yet, so build both hands explicitly.
    let mut cards = CardState {
        hands: vec![hand, vec![]],
        ..CardState::default()
    };
    let mut accumulations = std::collections::BTreeMap::new();
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut event_budget = 100;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        3,
        &std::collections::BTreeSet::new(),
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .expect("round start dispatch");
    (players[0].supply.food, pending)
}

#[test]
fn d048_gains_food_when_hand_occupations_outnumber_improvements() {
    assert_eq!(
        d048_round_start(3, 2).0,
        1,
        "3 occupations vs 2 minors pays 1"
    );
    assert_eq!(
        d048_round_start(7, 0).0,
        1,
        "7 occupations vs 0 minors pays 1"
    );
}

#[test]
fn d048_pays_nothing_when_improvements_match_or_lead() {
    assert_eq!(d048_round_start(2, 2).0, 0, "a tie pays nothing");
    assert_eq!(d048_round_start(1, 4).0, 0, "more minors pays nothing");
    assert_eq!(d048_round_start(0, 0).0, 0, "an empty hand pays nothing");
}

#[test]
fn d048_reads_the_owner_hand_not_the_start_player_hand() {
    // Round start acts for the start player while it resolves every seat's
    // cards, so the holder sitting at seat 1 must still be judged on seat 1's
    // hand. Seat 0's hand is deliberately the opposite shape.
    use agricola_re_ai::card_events::dispatch_start_round;
    use agricola_re_ai::cards::{CardKind, CardSet, CardState};
    use agricola_re_ai::model::Player;
    let set = CardSet {
        definitions: agricola_re_ai::cards::verified_band_d_cards(),
    };
    let ids_of = |kind: CardKind, take: usize| -> Vec<String> {
        set.definitions
            .iter()
            .filter(|card| card.kind == kind)
            .map(|card| card.id.clone())
            .cycle()
            .take(take)
            .collect()
    };
    let mut cards = CardState {
        hands: vec![
            ids_of(CardKind::MinorImprovement, 3),
            ids_of(CardKind::Occupation, 2),
        ],
        ..CardState::default()
    };
    cards.hands[0].extend(ids_of(CardKind::Occupation, 1));
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[1].played_cards.push("D048".into());
    let mut accumulations = std::collections::BTreeMap::new();
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut event_budget = 100;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        3,
        &std::collections::BTreeSet::new(),
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .expect("round start dispatch");
    assert_eq!(
        players[1].supply.food, 1,
        "seat 1 holds 2 occupations vs 0 minors"
    );
    assert_eq!(
        players[0].supply.food, 0,
        "seat 0 is not the holder and holds 3 minors vs 1 occupation"
    );
}

#[test]
fn d048_is_automatic() {
    let (_, pending) = d048_round_start(3, 1);
    assert!(pending.is_none(), "D048 grants food without a decision");
}

#[test]
fn d048_definition_matches_the_printed_card() {
    let card = agricola_re_ai::cards::verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D048")
        .expect("D048 definition");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Clay, 1)]);
    assert_eq!(card.points, 0);
    // The printed prerequisite is 「3部屋」 — 3 rooms, no other condition.
    let prerequisites: Vec<_> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            agricola_re_ai::cards::CardEffect::Prerequisite { rule } => Some(rule.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        prerequisites,
        vec![agricola_re_ai::cards::CardRequirement::MinimumRooms(3)]
    );
    // The ledger prints no pass-left clause: the card stays with its owner.
    assert!(!agricola_re_ai::card_zones::card_passes_left(&card));
}

#[test]
fn d048_prerequisite_needs_three_rooms() {
    let set = agricola_re_ai::cards::CardSet {
        definitions: agricola_re_ai::cards::verified_band_d_cards(),
    };
    let card = set.definition("D048").expect("D048 definition").clone();
    for rooms in [2usize, 3, 4] {
        let mut s = Scenario::new(2);
        s.set_rooms(0, rooms)
            .set_good(0, Good::Clay, 1)
            .set_good(0, Good::Food, 5);
        let player = s.player(0).clone();
        assert_eq!(
            agricola_re_ai::cards::can_play(&set, &card, &player, 3, 0),
            rooms >= 3,
            "D048 playable at {rooms} rooms"
        );
    }
}
