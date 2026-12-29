//! Tests for C081 資源拠点 (Material Hub) through the real engine paths.
//!
//! Card text (2016 Lookout / BGA wiki ledger):
//! 「すぐにこのカードに資材コマを2個ずつ置く。いずれかのプレイヤー（あなたを含む）が
//! 5個以上の木材か4個以上のレンガか3個以上の葦か3個以上の石材を取るたび、
//! あなたはそれと同じ種類の資材コマ1をこのカードから得る。」
//! On play: place 2 markers of each building material (wood/clay/reed/stone)
//! on this card. Whenever any player (the owner included) takes 5+ wood,
//! 4+ clay, 3+ reed or 3+ stone in one worker action, the owner takes 1
//! matching marker from this card.
//! Spec: data/bga-card-specs/C081.json
//! Contract cases: data/bga-card-tests/C081.json
//!   (C081-normal, C081-trigger-wood, C081-threshold-not-met,
//!    C081-owner-take, C081-exhausted, C081-prerequisite-not-met)
//!
//! Semantics notes for review:
//! - "取るたび" (each take) is one worker action: the taken amount is the
//!   used accumulation space's pre-placement pile — an accumulation space
//!   pays out everything, so the pre-count equals the amount taken (the same
//!   measurement the D140/D143/D146 family applies). An accumulation take-all
//!   (the only way to reach these thresholds on the printed board) fires
//!   exactly once per action; gains a card grants during the same action are
//!   not 「取る」 and never count.
//! - The gain comes out of the card's own limited markers (資材コマ1をこの
//!   カードから得る): an exhausted kind grants nothing and the emptied kind
//!   disappears from the card's multiset.

use agricola_re_ai::card_stack::{get_stack, CardStackToken};
use agricola_re_ai::cards::{
    verified_band_c_cards, verified_basic_card_set, CardDefinition, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundCard, Space};

fn c081_definition() -> CardDefinition {
    verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C081")
        .expect("C081 must be defined in verified_band_c_cards")
}

fn set_with_c081() -> CardSet {
    let mut set = verified_basic_card_set(2).unwrap();
    set.definitions.push(c081_definition());
    set
}

/// A 2p game where seat 0 holds C081 and the MajorImprovement round card is
/// revealed first (the action a 2p card game plays minor improvements on).
fn fixture() -> Game {
    let config = Config {
        players: 2,
        seed: 5,
        additional_action_space_enabled: false,
    };
    let set = set_with_c081();
    // CardState::from_hands requires each seat to start with 7 occupations
    // and 7 minor improvements (the standard dealt hand shape).
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == agricola_re_ai::cards::CardKind::Occupation && c.id != "C081")
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == agricola_re_ai::cards::CardKind::MinorImprovement && c.id != "C081")
        .map(|c| c.id.clone())
        .collect();
    assert!(
        occupations.len() >= 14,
        "basic set must deal 2x7 occupations"
    );
    assert!(minors.len() >= 14, "basic set must deal 2x7 minors");
    let hands = vec![
        // C081 counts as seat 0's 7th minor improvement: the dealt hand shape
        // is exactly 7 occupations + 7 minors per seat.
        [
            occupations[..7].to_vec(),
            minors[..6].to_vec(),
            vec!["C081".to_string()],
        ]
        .concat(),
        // Seat 1 keeps exactly 7 minors too (minors[6] goes undealt).
        [occupations[7..14].to_vec(), minors[7..14].to_vec()].concat(),
    ];
    let mut game = Game::with_cards_and_hands_with_start_player(config.clone(), set, hands, 0)
        .expect("game setup with C081 in seat 0's hand");
    if game.public.revealed[0] != RoundCard::MajorImprovement {
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&x| x == RoundCard::MajorImprovement)
            .expect("MajorImprovement must be in the round deck");
        game.hidden_round_deck[idx] = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::MajorImprovement;
    }
    game
}

/// Seat 0's supplies for a legal C081 play: cost wood 1 + clay 1,
/// prerequisites reed 1 + stone 1 (not consumed).
fn fund_for_play(game: &mut Game) {
    let p = &mut game.public.players[0];
    p.supply.wood = 2;
    p.supply.clay = 2;
    p.supply.reed = 1;
    p.supply.stone = 1;
}

fn play_c081(game: &mut Game) {
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C081".to_string(),
        },
    })
    .expect("C081 play through the MajorImprovement route");
}

fn marker_count(game: &Game, player: usize, good: Good) -> u32 {
    get_stack(&game.public.card_stacks, player, "C081")
        .map(|stack| stack.count(&CardStackToken::Good(good)))
        .unwrap_or(0)
}

fn c081_stack_len(game: &Game, player: usize) -> usize {
    get_stack(&game.public.card_stacks, player, "C081")
        .map(|stack| stack.len())
        .unwrap_or(0)
}

/// Seat 1 takes the whole Forest accumulation (a take of `amount` wood).
fn take_forest(game: &mut Game, amount: u32) {
    game.public.accumulations.insert(Space::Forest, amount);
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("forest take must succeed");
}

/// A worker action on a space that touches no threshold good (Day Laborer /
/// Fishing grant food, Farmland plows a field). Every space is single-use per
/// round, so the dummies in one round must pick distinct spaces.
fn dummy_action(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("dummy worker action must succeed");
}

/// Contract case C081-normal: on play, the card holds 2 markers of each
/// building material; the cost (wood 1 + clay 1) left the owner's supply and
/// the prerequisites (reed 1 + stone 1) were checked.
#[test]
fn c081_play_places_two_markers_of_each_material() {
    let mut game = fixture();
    fund_for_play(&mut game);
    play_c081(&mut game);

    assert!(game.public.players[0]
        .played_cards
        .contains(&"C081".to_string()));
    assert_eq!(marker_count(&game, 0, Good::Wood), 2);
    assert_eq!(marker_count(&game, 0, Good::Clay), 2);
    assert_eq!(marker_count(&game, 0, Good::Reed), 2);
    assert_eq!(marker_count(&game, 0, Good::Stone), 2);
    assert_eq!(c081_stack_len(&game, 0), 8);
    // Cost paid; prerequisites kept.
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(game.public.players[0].supply.reed, 1);
    assert_eq!(game.public.players[0].supply.stone, 1);
    // Playing the card itself paid (never gained) materials: no marker taken.
    assert_eq!(game.public.players[0].supply.wood, 1);
}

/// Contract case C081-trigger-wood: any player's take of 5+ wood makes the
/// owner take 1 wood marker from the card (owner's supply +1, card wood 1).
#[test]
fn c081_other_players_wood_take_grants_owner_one_marker() {
    let mut game = fixture();
    fund_for_play(&mut game);
    play_c081(&mut game);

    let owner_wood_before = game.public.players[0].supply.wood;
    // Seat 1 (active now) takes 6 wood in one action: >= 5 threshold.
    take_forest(&mut game, 6);

    assert_eq!(game.public.players[1].supply.wood, 6, "taker's own take");
    assert_eq!(
        game.public.players[0].supply.wood,
        owner_wood_before + 1,
        "owner gains exactly 1 wood from the card"
    );
    assert_eq!(marker_count(&game, 0, Good::Wood), 1);
    assert_eq!(marker_count(&game, 0, Good::Clay), 2);
    assert_eq!(c081_stack_len(&game, 0), 7);
}

/// Contract case C081-threshold-not-met: a take below the threshold grants
/// nothing (4 wood < 5).
#[test]
fn c081_take_below_threshold_grants_nothing() {
    let mut game = fixture();
    fund_for_play(&mut game);
    play_c081(&mut game);

    let owner_wood_before = game.public.players[0].supply.wood;
    take_forest(&mut game, 4);

    assert_eq!(game.public.players[1].supply.wood, 4);
    assert_eq!(game.public.players[0].supply.wood, owner_wood_before);
    assert_eq!(marker_count(&game, 0, Good::Wood), 2);
    assert_eq!(c081_stack_len(&game, 0), 8);
}

/// Contract case C081-owner-take: the owner's own take counts
/// (「いずれかのプレイヤー（あなたを含む）」).
#[test]
fn c081_owner_take_grants_owner_one_marker() {
    let mut game = fixture();
    fund_for_play(&mut game);
    play_c081(&mut game); // seat 0

    dummy_action(&mut game, Space::DayLaborer); // seat 1 passes
    let owner_wood_before = game.public.players[0].supply.wood;
    take_forest(&mut game, 5); // seat 0 takes 5 wood (owner's own take)

    // 5 taken + 1 granted from the card.
    assert_eq!(
        game.public.players[0].supply.wood,
        owner_wood_before + 5 + 1
    );
    assert_eq!(marker_count(&game, 0, Good::Wood), 1);
}

/// A take over the clay threshold (4+) grants the clay marker: the per-kind
/// thresholds are independent.
#[test]
fn c081_clay_threshold_grants_clay_marker() {
    let mut game = fixture();
    fund_for_play(&mut game);
    play_c081(&mut game);

    game.public.accumulations.insert(Space::ClayPit, 4);
    let owner_clay_before = game.public.players[0].supply.clay;
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("clay pit take must succeed");

    assert_eq!(game.public.players[1].supply.clay, 4);
    assert_eq!(
        game.public.players[0].supply.clay,
        owner_clay_before + 1,
        "owner gains 1 clay marker for the taker's 4-clay take"
    );
    assert_eq!(marker_count(&game, 0, Good::Clay), 1);
    assert_eq!(marker_count(&game, 0, Good::Wood), 2);
}

/// Contract case C081-exhausted: the card holds only 2 markers per kind; the
/// third qualifying take grants nothing and the kind is gone from the card.
/// Forest is single-use per round, so the two draining takes sit in
/// consecutive rounds (dummy Day Laborer actions pass the turns).
#[test]
fn c081_exhausted_kind_stops_granting() {
    let mut game = fixture();
    fund_for_play(&mut game);
    play_c081(&mut game); // seat 0, round 1

    // Round 1: seat 1's first qualifying take.
    take_forest(&mut game, 6); // wood marker 2 -> 1
    dummy_action(&mut game, Space::DayLaborer); // seat 0
    dummy_action(&mut game, Space::Fishing); // seat 1 -> round 2

    // Round 2: second qualifying take exhausts the wood kind.
    // A 2-clay take is below the clay threshold (4): no trigger, and it
    // occupies seat 0's next worker.
    dummy_action(&mut game, Space::ClayPit); // seat 0
    take_forest(&mut game, 6); // wood marker 1 -> 0
    assert_eq!(marker_count(&game, 0, Good::Wood), 0);
    assert_eq!(c081_stack_len(&game, 0), 6, "other kinds remain");
    dummy_action(&mut game, Space::Fishing); // seat 0
    dummy_action(&mut game, Space::DayLaborer); // seat 1 -> round 3

    // Round 3: a third qualifying take finds no wood marker: no gain.
    let owner_wood_before = game.public.players[0].supply.wood;
    dummy_action(&mut game, Space::DayLaborer); // seat 0
    take_forest(&mut game, 6); // seat 1
    assert_eq!(
        game.public.players[0].supply.wood, owner_wood_before,
        "exhausted kind grants nothing"
    );
    assert_eq!(marker_count(&game, 0, Good::Wood), 0);
    assert_eq!(c081_stack_len(&game, 0), 6);
}

/// Contract case C081-prerequisite-not-met: without reed (or stone) in stock
/// the play is rejected (prerequisite resource_at_least).
#[test]
fn c081_play_rejected_without_reed_or_stone() {
    let mut game = fixture();
    fund_for_play(&mut game);
    game.public.players[0].supply.reed = 0;
    let result = game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C081".to_string(),
        },
    });
    let err = result.expect_err("play without reed must be rejected");
    assert!(
        err.contains("prerequisite"),
        "expected a prerequisite failure, got: {err}"
    );
    assert!(!game.public.players[0]
        .played_cards
        .contains(&"C081".to_string()));
    // Nothing was created: the play never happened.
    assert_eq!(c081_stack_len(&game, 0), 0);

    // Stone-only failure behaves the same.
    fund_for_play(&mut game);
    game.public.players[0].supply.stone = 0;
    let result = game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C081".to_string(),
        },
    });
    assert!(
        result.err().is_some(),
        "play without stone must be rejected"
    );
}

#[test]
fn c081_real_saved_multiset_must_match_logged_replay() {
    let set = set_with_c081();
    let mut hands = vec![Vec::new(); 2];
    hands[0].push("C081".to_owned());
    for kind in [
        agricola_re_ai::cards::CardKind::MinorImprovement,
        agricola_re_ai::cards::CardKind::Occupation,
    ] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C081");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == agricola_re_ai::cards::CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 5,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    };
    work(&mut game, 0, Space::Forest);
    work(&mut game, 1, Space::Fishing);
    work(&mut game, 0, Space::ClayPit);
    work(&mut game, 1, Space::DayLaborer);
    work(&mut game, 0, Space::ReedBank);
    work(&mut game, 1, Space::Forest);
    work(&mut game, 0, Space::Fishing);
    work(&mut game, 1, Space::DayLaborer);

    while !game.legal_spaces().contains(&Space::WesternQuarry) {
        assert!(game.public.round < 8);
        work(&mut game, 0, Space::Fishing);
        work(&mut game, 1, Space::Forest);
        work(&mut game, 0, Space::DayLaborer);
        work(&mut game, 1, Space::ClayPit);
    }
    work(&mut game, 0, Space::WesternQuarry);
    work(&mut game, 1, Space::Forest);
    assert_eq!(game.public.active_player, 0);
    let supply = game.public.players[0].supply.clone();
    assert!(supply.get(Good::Wood) >= 1);
    assert!(supply.get(Good::Clay) >= 1);
    assert!(supply.get(Good::Reed) >= 1);
    assert!(supply.get(Good::Stone) >= 1);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C081".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0].supply.get(Good::Wood),
        supply.get(Good::Wood) - 1
    );
    assert_eq!(
        game.public.players[0].supply.get(Good::Clay),
        supply.get(Good::Clay) - 1
    );
    assert_eq!(c081_stack_len(&game, 0), 8);
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(marker_count(&game, 0, good), 2);
    }
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );

    let mut forged = game.clone();
    let stack =
        agricola_re_ai::card_stack::get_stack_mut(&mut forged.public.card_stacks, 0, "C081")
            .unwrap();
    stack.add(CardStackToken::Good(Good::Wood), 1).unwrap();
    assert_eq!(marker_count(&forged, 0, Good::Wood), 3);
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved C081 stack"), "{error}");
}
