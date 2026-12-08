//! Issue #574: play-time constraints, dynamic costs and ongoing penalties
//! (A020 畝立て鋤, A054 信用貸し, B033 暖炉, B036 ガラスビン, C032 張出便所,
//! D037 彫像, D050 対外援助, E155 空想家).
//!
//! The engine cases drive the production play paths (Lessons for the
//! occupation, MajorImprovement for minors) and the real round end
//! (resume_post_work), so the dynamic cost payment, the play-window
//! prerequisites, the cross-player card-count bound, the renovation /
//! round-12-14-space / family-growth bans, and the A054 non-harvest
//! round-end payment are exercised exactly as a game reaches them.
//! The `can_play`-level cases pin the cost and window boundaries directly.

use agricola_re_ai::cards::{
    can_play, cards_playable, verified_band_a_cards, verified_band_b_cards, verified_band_c_cards,
    verified_band_d_cards, verified_band_e_cards, verified_basic_card_set, CardDefinition,
    CardEffect, CardKind, CardSet, DynamicCost, PassiveRule,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{
    Animal, Config, Game, House, Improvement, Player, RoundCard, Space, Tile,
};
use agricola_re_ai::registry::build_default_registry;
use std::collections::BTreeSet;

const ISSUE_574_CARDS: [&str; 8] = [
    "A020", "A054", "B033", "B036", "C032", "D037", "D050", "E155",
];

fn band_definition(id: &str) -> CardDefinition {
    for band in [
        verified_band_a_cards(),
        verified_band_b_cards(),
        verified_band_c_cards(),
        verified_band_d_cards(),
        verified_band_e_cards(),
    ] {
        if let Some(card) = band.into_iter().find(|card| card.id == id) {
            return card;
        }
    }
    panic!("{id} must be defined in a verified band pool");
}

/// Two-player base set plus the requested Issue #574 definitions.
fn set_with(ids: &[&str]) -> CardSet {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    for band in [
        verified_band_a_cards(),
        verified_band_b_cards(),
        verified_band_c_cards(),
        verified_band_d_cards(),
        verified_band_e_cards(),
    ] {
        for card in band {
            if ids.contains(&card.id.as_str()) {
                set.definitions.push(card);
            }
        }
    }
    set
}

/// 7+7 hand layout with the requested occupations/minors in seat 0's hand.
/// The base two-player set holds 13 occupations, one short of the 14 the two
/// hands need, so every fixture set also carries E155 (it is either the
/// requested occupation or an unused filler).
fn hands_with(
    set: &CardSet,
    seat0_occupations: &[&str],
    seat0_minors: &[&str],
) -> Vec<Vec<String>> {
    let fill_occ = 7 - seat0_occupations.len();
    let fill_min = 7 - seat0_minors.len();
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| {
            card.kind == CardKind::Occupation && !seat0_occupations.contains(&card.id.as_str())
        })
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| {
            card.kind == CardKind::MinorImprovement && !seat0_minors.contains(&card.id.as_str())
        })
        .map(|card| card.id.clone())
        .collect();
    assert!(
        occupations.len() >= fill_occ + 7,
        "need enough filler occupations"
    );
    assert!(minors.len() >= fill_min + 7, "need enough filler minors");
    vec![
        [
            seat0_minors
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            seat0_occupations
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            occupations[..fill_occ].to_vec(),
            minors[..fill_min].to_vec(),
        ]
        .concat(),
        [
            occupations[fill_occ..fill_occ + 7].to_vec(),
            minors[fill_min..fill_min + 7].to_vec(),
        ]
        .concat(),
    ]
}

/// Two-player fixed-seed game with the requested cards in seat 0's hand,
/// advanced to `round` through the real start_round path. E155 always rides
/// in the set: either as the requested occupation or as the 14th filler
/// occupation the two 7+7 hands need.
fn fixture(minors: &[&str], seat0_occupation: Option<&str>, round: u8) -> Game {
    let occupations: Vec<&str> = seat0_occupation.into_iter().collect();
    let mut ids = vec!["E155"];
    ids.extend(minors.iter().copied());
    ids.extend(occupations.iter().copied());
    let set = set_with(&ids);
    let hands = hands_with(&set, &occupations, minors);
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("issue #574 fixture setup");
    while game.public.round < round {
        game.start_round().expect("advance through start_round");
    }
    game.public.active_player = 0;
    game
}

/// Teleport a definition into seat 0's played area, keeping the
/// one-zone-per-definition partition valid (no on-play effect fires).
fn teleport_into_play(game: &mut Game, id: &str) {
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|h| h != id);
    }
    game.cards.undealt.retain(|h| h != id);
    game.public.players[0].played_cards.push(id.to_owned());
}

/// Move `n` distinct base-set minors of seat 1 into their played area
/// (definition lookups stay valid; the C032 bound only counts them).
fn give_seat1_played_minors(game: &mut Game, n: usize) {
    let filler: Vec<String> = game
        .card_set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "C032")
        .take(n)
        .map(|card| card.id.clone())
        .collect();
    assert_eq!(filler.len(), n, "need {n} distinct filler minors");
    for id in filler {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|h| *h != id);
        }
        game.cards.undealt.retain(|h| *h != id);
        game.public.players[1].played_cards.push(id);
    }
}

fn play_minor(id: &str) -> Action {
    Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: id.to_owned(),
        },
    }
}

// ---------------------------------------------------------------------------
// A020 畝立て鋤 (Double-Turn Plow): round-scaled cost + up to 2 fields
// ---------------------------------------------------------------------------

#[test]
fn a020_cost_schedule_boundary() {
    let set = set_with(&["A020"]);
    let card = set.definition("A020").unwrap();
    let mut p = Player::new(0, 0);
    p.supply.grain = 1;
    // Rounds 1-3: grain 1 only.
    for round in 1..=3 {
        assert!(
            can_play(&set, card, &p, 0, round),
            "round {round} costs grain 1 only"
        );
    }
    // From round 4 the printed schedule adds food 1.
    assert!(!can_play(&set, card, &p, 0, 4));
    p.supply.food = 1;
    assert!(can_play(&set, card, &p, 0, 4));
    assert!(can_play(&set, card, &p, 0, 5));
    // The play window closes after round 5 regardless of affordability.
    assert!(!can_play(&set, card, &p, 0, 6));
}

#[test]
fn a020_round3_plays_paying_grain_only_and_plows_two_fields() {
    let mut game = fixture(&["A020"], None, 3);
    game.public.players[0].supply.grain = 1;
    let food_before = game.public.players[0].supply.food;
    game.apply(play_minor("A020"))
        .expect("A020 plays for grain 1 in round 3");
    let p = &game.public.players[0];
    assert_eq!(p.fields(), 2, "the on-play plow places two fields");
    assert_eq!(p.supply.grain, 0, "exactly the printed grain 1 is paid");
    assert_eq!(p.supply.food, food_before, "round 3 pays no food surcharge");
}

#[test]
fn a020_round4_food_surcharge_boundary() {
    let mut game = fixture(&["A020"], None, 4);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.food = 0;
    // Grain alone is no longer enough in round 4; the state is untouched.
    let err = game.apply(play_minor("A020")).unwrap_err();
    assert!(err.contains("cannot pay"), "unexpected error: {err}");
    assert!(game.cards.hands[0].iter().any(|id| id == "A020"));
    assert_eq!(game.public.players[0].fields(), 0);
    // With the food surcharge the play succeeds and pays both.
    game.public.players[0].supply.food = 1;
    game.apply(play_minor("A020"))
        .expect("round 4 pays grain 1 + food 1");
    let p = &game.public.players[0];
    assert_eq!(p.fields(), 2);
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 0);
}

#[test]
fn a020_play_window_closes_after_round5() {
    let mut game = fixture(&["A020"], None, 6);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.food = 5;
    let err = game.apply(play_minor("A020")).unwrap_err();
    assert!(
        err.contains("cannot pay"),
        "round 6 is past the printed window: {err}"
    );
    assert!(game.cards.hands[0].iter().any(|id| id == "A020"));
}

// ---------------------------------------------------------------------------
// A054 信用貸し (Credit): +5 food, 1 food or a begging marker at the end of
// every round that does not end with a harvest
// ---------------------------------------------------------------------------

#[test]
fn a054_gains_five_food_on_play() {
    let mut game = fixture(&["A054"], None, 1);
    game.public.players[0].supply.food = 3;
    game.apply(play_minor("A054")).expect("A054 has no cost");
    assert_eq!(game.public.players[0].supply.food, 8);
}

/// Complete a non-harvest round through the production placement path:
/// p0 plays A054, p1 takes two accumulating spaces, p0 plows once, and p1's
/// final placement ends the round (quota 2+2). The end-of-round payment
/// fires once for the owner, including the round the card was played.
#[test]
fn a054_pays_one_food_at_end_of_played_non_harvest_round() {
    let mut game = fixture(&["A054"], None, 1);
    game.public.players[0].supply.food = 3;
    game.apply(play_minor("A054")).expect("play A054");
    assert_eq!(game.public.players[0].supply.food, 8);
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("seat 1 forest");
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 1 },
    })
    .expect("seat 0 plow (no food involved)");
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("seat 1 clay pit ends the round");
    assert_eq!(game.public.round, 2, "the round must have completed");
    assert_eq!(
        game.public.players[0].supply.food, 7,
        "exactly one food is charged at the end of the non-harvest round"
    );
    assert_eq!(game.public.players[0].begging, 0);
}

#[test]
fn a054_takes_begging_marker_when_food_is_empty() {
    let mut game = fixture(&["A054"], None, 1);
    game.apply(play_minor("A054")).expect("play A054");
    game.public.players[0].supply.food = 0;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("forest");
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 1 },
    })
    .expect("plow");
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("round end");
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].begging, 1,
        "with no food the owner takes a begging marker instead"
    );
    assert_eq!(game.public.players[0].supply.food, 0);
}

/// Harvest rounds charge nothing: identical fixtures with and without A054
/// in play must reach round 5 with the same food and no begging markers.
#[test]
fn a054_harvest_round_end_takes_no_payment() {
    let run = |with_card: bool| {
        let config = Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set_with(&["A054"])).unwrap();
        while game.public.round < 4 {
            game.start_round().unwrap();
        }
        if with_card {
            teleport_into_play(&mut game, "A054");
        }
        game.public.used = BTreeSet::from([Space::Farmland]);
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] -= 1;
        game.public.active_player = 0;
        game.public.players[0].supply.food = 10;
        game.public.players[1].supply.food = 10;
        game.apply_with_harvest_policy(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            &SimpleHarvestDetails,
        )
        .expect("day laborer completes the round-4 harvest");
        game
    };
    let with = run(true);
    let without = run(false);
    assert_eq!(with.public.round, 5);
    assert_eq!(
        with.public.players[0].supply.food, without.public.players[0].supply.food,
        "the harvest round end must not charge A054"
    );
    assert_eq!(with.public.players[0].begging, 0);
}

// ---------------------------------------------------------------------------
// B033 暖炉 (Mantlepiece): +1 point per unstarted round, renovation ban
// ---------------------------------------------------------------------------

#[test]
fn b033_grants_point_per_unstarted_round_and_forbids_renovation() {
    let mut game = fixture(&["B033"], None, 1);
    // House redevelopment is a round-deck space: reveal it explicitly so the
    // positive control does not depend on the per-seed shuffle order.
    game.public.revealed.push(RoundCard::HouseRedevelopment);
    let p = &mut game.public.players[0];
    p.house = House::Clay;
    p.supply.reed = 2;
    p.supply.stone = 2;
    // Positive control: the clay house could still renovate right now.
    assert!(game.legal_spaces().contains(&Space::HouseRedevelopment));
    game.apply(play_minor("B033"))
        .expect("B033 plays for stone 1");
    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, 1, "B033 costs stone 1");
    assert_eq!(
        p.bonus_points, 13,
        "rounds 2-14 are still unstarted in round 1"
    );
    assert_eq!(p.card_points, -3, "the printed -3 points apply");
    assert!(
        !game.legal_spaces().contains(&Space::HouseRedevelopment),
        "the renovation space leaves the legal listing"
    );
    game.public.active_player = 0;
    let err = game
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .unwrap_err();
    assert!(err.contains("Mantlepiece"), "unexpected error: {err}");
}

#[test]
fn b033_boundary_zero_bonus_in_final_round() {
    let mut game = fixture(&["B033"], None, 14);
    let p = &mut game.public.players[0];
    p.house = House::Stone;
    p.supply.stone = 1;
    game.apply(play_minor("B033"))
        .expect("B033 still plays in round 14");
    let p = &game.public.players[0];
    assert_eq!(p.bonus_points, 0, "no unstarted rounds remain");
    assert_eq!(p.card_points, -3);
}

// ---------------------------------------------------------------------------
// B036 ガラスビン (Bottles): (1 clay + 1 food) per family member, 4 points
// ---------------------------------------------------------------------------

#[test]
fn b036_cost_scales_with_family_members() {
    let set = set_with(&["B036"]);
    let card = set.definition("B036").unwrap();
    let mut p = Player::new(0, 0);
    p.supply.clay = 5;
    p.supply.food = 5;
    for family in 2..=4 {
        p.family = family;
        assert!(
            can_play(&set, card, &p, 0, 3),
            "affordable for {family} members"
        );
    }
    // Boundary: one short on either good blocks the play.
    p.family = 4;
    p.supply.clay = 3;
    assert!(!can_play(&set, card, &p, 0, 3));
    p.supply.clay = 4;
    p.supply.food = 3;
    assert!(!can_play(&set, card, &p, 0, 3));
}

#[test]
fn b036_pays_family_scaled_cost_and_scores_four_points() {
    let mut game = fixture(&["B036"], None, 1);
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.food = 2;
    game.apply(play_minor("B036"))
        .expect("two members pay 2 clay + 2 food");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.card_points, 4);
}

#[test]
fn b036_insufficient_cost_is_rejected_transactionally() {
    let mut game = fixture(&["B036"], None, 1);
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.food = 2;
    let err = game.apply(play_minor("B036")).unwrap_err();
    assert!(err.contains("cannot pay"), "unexpected error: {err}");
    assert!(
        game.cards.hands[0].iter().any(|id| id == "B036"),
        "still in hand"
    );
    assert_eq!(game.public.players[0].supply.clay, 1, "nothing was paid");
    assert_eq!(game.public.players[0].card_points, 0);
}

// ---------------------------------------------------------------------------
// C032 張出便所 (Abort Oriel): unplayable while ANY player holds >= 5 cards
// ---------------------------------------------------------------------------

#[test]
fn c032_unplayable_when_any_player_reaches_five_cards() {
    let set = set_with(&["C032"]);
    let card = set.definition("C032").unwrap();
    let mut owner = Player::new(0, 0);
    owner.supply.clay = 2;
    let mut other = Player::new(1, 0);
    other.played_cards = (0..4).map(|i| format!("filler{i}")).collect();
    // Four cards in play: legal for everyone at the table.
    assert!(cards_playable(
        &set,
        card,
        &owner,
        0,
        3,
        &[owner.clone(), other.clone()]
    ));
    // The owner reaching five themselves also closes the card.
    let mut crowded_owner = owner.clone();
    crowded_owner.played_cards = (0..5).map(|i| format!("filler{i}")).collect();
    assert!(!cards_playable(
        &set,
        card,
        &crowded_owner.clone(),
        0,
        3,
        &[crowded_owner, other.clone()]
    ));
    // The fifth card on the OTHER side closes it too.
    other.played_cards.push("filler5".into());
    assert!(!cards_playable(
        &set,
        card,
        &owner.clone(),
        0,
        3,
        &[owner, other]
    ));

    // Engine path: the play is rejected and the state is untouched.
    let mut game = fixture(&["C032"], None, 1);
    game.public.players[0].supply.clay = 2;
    give_seat1_played_minors(&mut game, 5);
    let err = game.apply(play_minor("C032")).unwrap_err();
    assert!(
        err.contains("MaxCardsInPlayAnyPlayer"),
        "unexpected error: {err}"
    );
    assert!(
        game.cards.hands[0].iter().any(|id| id == "C032"),
        "still in hand"
    );
    assert_eq!(game.public.players[0].supply.clay, 2, "nothing was paid");
}

#[test]
fn c032_plays_under_the_limit_and_scores_three_points() {
    let mut game = fixture(&["C032"], None, 1);
    game.public.players[0].supply.clay = 2;
    give_seat1_played_minors(&mut game, 4);
    game.apply(play_minor("C032"))
        .expect("four played cards keep C032 open");
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.card_points, 3);
}

/// The printed count is "cards in front of you": purchased major improvements
/// (`Player::improvements`) count on top of played occupations and minors,
/// exactly like the established `improvement_count_in_front` convention.
#[test]
fn c032_counts_purchased_major_improvements_toward_the_bound() {
    let set = set_with(&["C032"]);
    let card = set.definition("C032").unwrap();
    let player_with = |played: usize, majors: usize| {
        let mut p = Player::new(0, 0);
        p.supply.clay = 2;
        p.played_cards = (0..played).map(|i| format!("filler{i}")).collect();
        for improvement in [Improvement::Well, Improvement::Joinery]
            .into_iter()
            .take(majors)
        {
            p.improvements.push(improvement);
        }
        p
    };
    // 2 occupations + 2 minors + 2 majors = 6 cards in front: closed.
    let six = player_with(4, 2);
    assert!(!cards_playable(
        &set,
        card,
        &six,
        0,
        3,
        &[six.clone(), player_with(0, 0)]
    ));
    // The same 4 played cards plus exactly one major = 5 in front: still closed.
    let five = player_with(4, 1);
    assert!(!cards_playable(
        &set,
        card,
        &five,
        0,
        3,
        &[five.clone(), player_with(0, 0)]
    ));
    // Without the major the same layout keeps the card open.
    let four = player_with(4, 0);
    assert!(cards_playable(
        &set,
        card,
        &four,
        0,
        3,
        &[four.clone(), player_with(0, 0)]
    ));
}

/// Engine path: one purchased major on the other side tips the table over the
/// bound, the play is rejected without payment, and the same play succeeds
/// once the major is gone (nothing else changed).
#[test]
fn c032_engine_rejects_when_majors_push_the_table_over_five() {
    let mut game = fixture(&["C032"], None, 1);
    game.public.players[0].supply.clay = 2;
    give_seat1_played_minors(&mut game, 4);
    game.public.players[1].improvements.push(Improvement::Well);
    let err = game.apply(play_minor("C032")).unwrap_err();
    assert!(
        err.contains("MaxCardsInPlayAnyPlayer"),
        "unexpected error: {err}"
    );
    assert!(
        game.cards.hands[0].iter().any(|id| id == "C032"),
        "still in hand"
    );
    assert_eq!(game.public.players[0].supply.clay, 2, "nothing was paid");
    // The single major was the difference: with it popped C032 plays.
    game.public.players[1].improvements.pop();
    game.apply(play_minor("C032"))
        .expect("4 played cards without the major stay open");
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].card_points, 3);
}

// ---------------------------------------------------------------------------
// D037 彫像 (Sculpture): unplayed rounds > unused farmyard spaces, 2 points
// ---------------------------------------------------------------------------

#[test]
fn d037_playable_only_when_unplayed_rounds_exceed_unused_spaces() {
    let mut game = fixture(&["D037"], None, 10);
    // Cells 0 and 5 are the starting rooms; filling 6.. leaves exactly four
    // unused farmyard spaces, and 14 - 10 = 4 unplayed rounds.
    for cell in game.public.players[0].farm.iter_mut().skip(6) {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    game.public.players[0].supply.stone = 1;
    // Equality does not satisfy the printed comparison.
    let err = game.apply(play_minor("D037")).unwrap_err();
    assert!(err.contains("cannot pay"), "unexpected error: {err}");
    assert!(game.cards.hands[0].iter().any(|id| id == "D037"));
    assert_eq!(game.public.players[0].supply.stone, 1, "nothing was paid");
    // One fewer unused space tips the comparison and the play succeeds.
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.apply(play_minor("D037"))
        .expect("4 unplayed rounds > 3 unused spaces");
    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, 0);
    assert_eq!(p.card_points, 2);
}

#[test]
fn d037_unplayable_in_final_round_even_with_full_farm() {
    let mut game = fixture(&["D037"], None, 14);
    for cell in game.public.players[0].farm.iter_mut() {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    game.public.players[0].supply.stone = 1;
    let err = game.apply(play_minor("D037")).unwrap_err();
    assert!(
        err.contains("cannot pay"),
        "0 unplayed rounds can never exceed 0 unused spaces: {err}"
    );
}

// ---------------------------------------------------------------------------
// D050 対外援助 (Foreign Aid): +6 food, round 12-14 spaces banned for good
// ---------------------------------------------------------------------------

#[test]
fn d050_play_window_closes_after_round11() {
    let set = set_with(&["D050"]);
    let card = set.definition("D050").unwrap();
    let p = Player::new(0, 0);
    assert!(can_play(&set, card, &p, 0, 11));
    assert!(!can_play(&set, card, &p, 0, 12));
}

#[test]
fn d050_gains_six_food_and_blocks_round_12_to_14_spaces() {
    let mut game = fixture(&["D050"], None, 11);
    let before = game.public.players[0].supply.food;
    game.apply(play_minor("D050"))
        .expect("D050 plays in round 11");
    assert_eq!(game.public.players[0].supply.food, before + 6);

    // Advance to round 12: the round-12 space is now revealed and banned.
    while game.public.round < 12 {
        game.start_round().expect("advance to round 12");
    }
    game.public.active_player = 0;
    assert!(
        game.public.revealed.len() >= 12,
        "round 12 must be revealed"
    );
    let round12_space = Space::from(game.public.revealed[11]);
    assert!(
        !game.legal_spaces().contains(&round12_space),
        "the round-12 space leaves the D050 owner's legal listing"
    );
    let err = game
        .apply(Action {
            space: round12_space,
            detail: Detail::None,
        })
        .unwrap_err();
    assert!(err.contains("Foreign Aid"), "unexpected error: {err}");
    // Unrelated spaces stay usable.
    assert!(game.legal_spaces().contains(&Space::DayLaborer));

    // The ban persists: the round-13 space is barred as well once revealed.
    while game.public.round < 13 {
        game.start_round().expect("advance to round 13");
    }
    game.public.active_player = 0;
    let round13_space = Space::from(game.public.revealed[12]);
    assert!(!game.legal_spaces().contains(&round13_space));
    let err = game
        .apply(Action {
            space: round13_space,
            detail: Detail::None,
        })
        .unwrap_err();
    assert!(err.contains("Foreign Aid"), "unexpected error: {err}");
}

// ---------------------------------------------------------------------------
// E155 空想家 (Visionary): round<=4 bundle, conditional growth ban to r11
// ---------------------------------------------------------------------------

/// The FamilyGrowthNoRoom action space is a round-deck card, so the fixture
/// reveals it explicitly (the established engine-test idiom) instead of
/// depending on the per-seed shuffle order.
fn visionary_played_fixture(round: u8, others_grown: bool) -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set_with(&["E155"])).expect("visionary fixture");
    teleport_into_play(&mut game, "E155");
    while game.public.round < round {
        game.start_round().expect("advance");
    }
    game.public.revealed.push(RoundCard::FamilyGrowthNoRoom);
    if others_grown {
        game.public.players[1].family = 3;
    }
    game.public.active_player = 0;
    game
}

/// One empty-cell stable holds one boar; the pet slot holds the second, so
/// the whole printed bundle is placeable on an otherwise bare farm.
fn give_boar_capacity(game: &mut Game) {
    game.public.players[0].farm[1].stable = true;
}

#[test]
fn e155_round4_plays_with_the_full_bundle() {
    let mut game = fixture(&[], Some("E155"), 4);
    give_boar_capacity(&mut game);
    let before_stone = game.public.players[0].supply.stone;
    let before_vegetable = game.public.players[0].supply.vegetable;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E155".to_owned(),
        },
    })
    .expect("E155 plays through Lessons");
    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, before_stone + 1);
    assert_eq!(p.supply.vegetable, before_vegetable + 1);
    assert_eq!(p.animal_count(Animal::Boar), 2, "two wild boar arrive");
}

#[test]
fn e155_round5_gains_nothing() {
    let mut game = fixture(&[], Some("E155"), 5);
    give_boar_capacity(&mut game);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E155".to_owned(),
        },
    })
    .expect("E155 still plays after round 4, without the bundle");
    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, 0);
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(p.animal_count(Animal::Boar), 0);
}

/// The growth ban runs through round 11 INCLUSIVE while any other player has
/// not yet grown their family.
#[test]
fn e155_blocks_family_growth_through_round11_inclusive() {
    for round in [8, 11] {
        let mut game = visionary_played_fixture(round, false);
        assert!(
            !game.legal_spaces().contains(&Space::FamilyGrowthNoRoom),
            "round {round}: the growth space must leave the legal listing"
        );
        let err = game
            .apply(Action {
                space: Space::FamilyGrowthNoRoom,
                detail: Detail::None,
            })
            .unwrap_err();
        assert!(
            err.contains("Visionary"),
            "round {round}: unexpected error: {err}"
        );
        assert_eq!(
            game.public.players[0].family, 2,
            "no family member was added"
        );
    }
}

/// Escape condition: every other player has grown (family above 2), the
/// owner may grow again even before round 12.
#[test]
fn e155_escape_when_all_others_grown() {
    let mut game = visionary_played_fixture(8, true);
    assert!(game.legal_spaces().contains(&Space::FamilyGrowthNoRoom));
    game.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    })
    .expect("all others grown -> the ban no longer applies");
    assert_eq!(game.public.players[0].family, 3);
}

/// Hard release condition: from round 12 the ban lapses regardless of the
/// other players' families.
#[test]
fn e155_ban_lifts_at_round12() {
    let mut game = visionary_played_fixture(12, false);
    assert!(game.legal_spaces().contains(&Space::FamilyGrowthNoRoom));
    game.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    })
    .expect("round 12 lifts the Visionary ban");
    assert_eq!(game.public.players[0].family, 3);
}

// ---------------------------------------------------------------------------
// Registry reachability: every Issue #574 definition is registered and the
// effect vocabulary stays exactly as specified.
// ---------------------------------------------------------------------------

#[test]
fn issue574_definitions_are_registry_reachable_with_expected_effects() {
    let registry = build_default_registry().expect("default registry builds");
    for id in ISSUE_574_CARDS {
        let card = band_definition(id);
        let registered = registry
            .get_by_external(id)
            .unwrap_or_else(|| panic!("{id} must be reachable through the registry"));
        assert_eq!(
            registered.to_card_definition(),
            card,
            "{id} registry mismatch"
        );
    }
    // Spot-check the effect vocabulary that carries this issue's mechanics.
    let a020 = band_definition("A020");
    assert!(a020
        .effects
        .iter()
        .any(|e| matches!(e, CardEffect::DynamicCost(DynamicCost::RoundScaled { .. }))));
    let b036 = band_definition("B036");
    assert!(b036.effects.iter().any(|e| matches!(
        e,
        CardEffect::DynamicCost(DynamicCost::PerFamilyMember { .. })
    )));
    let e155 = band_definition("E155");
    assert!(e155.effects.iter().any(|e| matches!(
        e,
        CardEffect::Passive {
            rule: PassiveRule::ForbidFamilyGrowth { .. }
        }
    )));
}
