//! Integration tests for the `predicate: round_in` shared foundation
//! (`RoundFilter`, `CardRequirement::RoundIn`, `AfterRenovationInRounds`,
//! `OnPlayGainInRounds`, `StartRoundGainInRounds`, `AfterWorkerGainInRounds`)
//! and its application to B134 名家録の編纂者 (Housebook Master).

use agricola_re_ai::card_pool::CardReview;
use agricola_re_ai::cards::{
    can_play, card_set_for_game, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
    PostPlayDestination, RoundFilter,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, House, Player, RoundCard, Space};
use agricola_re_ai::registry::{build_default_registry, CardRegistryBuilder};

fn ensure_revealed(game: &mut Game, card: RoundCard) {
    if !game.public.revealed.contains(&card) {
        game.public.revealed.push(card);
    }
}

fn renovate_action() -> Action {
    Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    }
}

/// Build a valid `Game` using the standard verified card pool (optionally
/// augmented with one synthetic test card) and place `card_id` in seat 0's hand.
fn game_with_card_in_seat0(
    players: usize,
    seed: u64,
    extra_card: Option<CardDefinition>,
    card_id: &str,
) -> Game {
    let mut set = card_set_for_game(players, true);
    if let Some(card) = extra_card {
        set.definitions.push(card);
    }
    let target_kind = set
        .definition(card_id)
        .unwrap_or_else(|| panic!("{card_id} must exist in card set"))
        .kind;
    let occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && c.id != card_id)
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != card_id)
        .map(|c| c.id.clone())
        .collect();
    let mut hands = vec![Vec::<String>::new(); players];
    let mut oi = 0usize;
    let mut mi = 0usize;
    for (seat, hand) in hands.iter_mut().enumerate() {
        let need_occ = if seat == 0 && target_kind == CardKind::Occupation {
            6
        } else {
            7
        };
        let need_minor = if seat == 0 && target_kind == CardKind::MinorImprovement {
            6
        } else {
            7
        };
        if seat == 0 {
            hand.push(card_id.to_owned());
        }
        for _ in 0..need_occ {
            hand.push(occs[oi].clone());
            oi += 1;
        }
        for _ in 0..need_minor {
            hand.push(minors[mi].clone());
            mi += 1;
        }
    }
    Game::with_cards_and_hands(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
    )
    .expect("game creation succeeds")
}

fn game_with_b134_in_play(round: u8, start_house: House) -> Game {
    let set = card_set_for_game(3, true);
    let mut game = Game::with_cards(
        Config {
            players: 3,
            seed: 42,
            ..Config::default()
        },
        set,
    )
    .expect("3p game");
    game.public.round = round;
    ensure_revealed(&mut game, RoundCard::HouseRedevelopment);
    let p = &mut game.public.players[0];
    p.house = start_house;
    p.supply.clay = 10;
    p.supply.stone = 10;
    p.supply.reed = 10;
    p.supply.food = 0;
    p.bonus_points = 0;
    p.played_cards.push("B134".to_owned());
    game
}

#[test]
fn round_filter_validation_and_matching() {
    let valid = RoundFilter::new(vec![1, 7, 14]);
    assert!(valid.validate().is_ok());
    assert!(valid.matches(1));
    assert!(valid.matches(7));
    assert!(valid.matches(14));
    assert!(!valid.matches(2));

    let range = RoundFilter::range(5, 8);
    assert!(range.validate().is_ok());
    assert_eq!(range.rounds, vec![5, 6, 7, 8]);

    assert!(RoundFilter::new(vec![]).validate().is_err());
    assert!(RoundFilter::new(vec![0, 1]).validate().is_err());
    assert!(RoundFilter::new(vec![1, 15]).validate().is_err());
}

#[test]
fn registry_rejects_invalid_round_in_filters() {
    let bad_prereq_res = CardRegistryBuilder::new()
        .add_card(
            "T_BAD_PREREQ".to_owned(),
            CardKind::MinorImprovement,
            vec![],
            0,
            vec![CardEffect::Prerequisite {
                rule: CardRequirement::RoundIn(RoundFilter::new(vec![0, 7])),
            }],
            None,
            PostPlayDestination::PlayedArea,
            CardReview::unverified("T_BAD_PREREQ"),
        )
        .and_then(|b| b.freeze());
    assert!(bad_prereq_res.is_err());

    let bad_effect_res = CardRegistryBuilder::new()
        .add_card(
            "T_BAD_EFF".to_owned(),
            CardKind::Occupation,
            vec![],
            0,
            vec![CardEffect::OnPlayGainInRounds {
                rounds: RoundFilter::new(vec![]),
                goods: vec![(Good::Food, 1)],
                points: 0,
            }],
            None,
            PostPlayDestination::PlayedArea,
            CardReview::unverified("T_BAD_EFF"),
        )
        .and_then(|b| b.freeze());
    assert!(bad_effect_res.is_err());
}

#[test]
fn card_requirement_round_in_gates_playability() {
    let card = CardDefinition {
        id: "T_ROUND_PREREQ".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        use_limit: None,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::RoundIn(RoundFilter::new(vec![3, 6, 9, 12])),
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    let set = CardSet {
        definitions: vec![card.clone()],
    };
    let player = Player::new(0, 0);

    for r in 1..=14 {
        let expected = matches!(r, 3 | 6 | 9 | 12);
        assert_eq!(
            can_play(&set, &card, &player, r, 0),
            expected,
            "round {r} playability mismatch"
        );
    }
}

#[test]
fn on_play_gain_in_rounds_fires_only_in_allowed_rounds() {
    let card = CardDefinition {
        id: "T_ON_PLAY_ROUNDS".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        effects: vec![CardEffect::OnPlayGainInRounds {
            rounds: RoundFilter::new(vec![2, 5]),
            goods: vec![(Good::Wood, 2)],
            points: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    };

    // Round 2: in filter -> grants 2 wood + 1 bonus point.
    let mut g_hit = game_with_card_in_seat0(2, 7, Some(card.clone()), "T_ON_PLAY_ROUNDS");
    g_hit.public.round = 2;
    let wood_before = g_hit.public.players[0].supply.wood;
    g_hit
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "T_ON_PLAY_ROUNDS".to_owned(),
            },
        })
        .expect("play in round 2 succeeds");
    assert_eq!(g_hit.public.players[0].supply.wood, wood_before + 2);
    assert_eq!(g_hit.public.players[0].bonus_points, 1);

    // Round 3: outside filter -> grants nothing.
    let mut g_miss = game_with_card_in_seat0(2, 7, Some(card), "T_ON_PLAY_ROUNDS");
    g_miss.public.round = 3;
    let wood_before = g_miss.public.players[0].supply.wood;
    g_miss
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "T_ON_PLAY_ROUNDS".to_owned(),
            },
        })
        .expect("play in round 3 succeeds");
    assert_eq!(g_miss.public.players[0].supply.wood, wood_before);
    assert_eq!(g_miss.public.players[0].bonus_points, 0);
}

#[test]
fn after_worker_gain_in_rounds_checks_both_space_and_round() {
    let card = CardDefinition {
        id: "T_AFTER_WORKER_ROUNDS".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        effects: vec![CardEffect::AfterWorkerGainInRounds {
            spaces: vec![Space::DayLaborer],
            rounds: RoundFilter::new(vec![1, 4]),
            goods: vec![(Good::Grain, 1)],
            points: 0,
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut set = card_set_for_game(2, true);
    set.definitions.push(card);

    // Round 1 + DayLaborer -> fires (+1 grain).
    let mut g_hit = Game::with_cards(
        Config {
            players: 2,
            seed: 11,
            ..Config::default()
        },
        set.clone(),
    )
    .expect("game");
    g_hit.public.round = 1;
    g_hit.public.active_player = 0;
    g_hit.public.players[0]
        .played_cards
        .push("T_AFTER_WORKER_ROUNDS".to_owned());
    g_hit
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("day laborer round 1");
    assert_eq!(g_hit.public.players[0].supply.grain, 1);

    // Round 2 + DayLaborer -> does not fire (round mismatch).
    let mut g_wrong_round = Game::with_cards(
        Config {
            players: 2,
            seed: 11,
            ..Config::default()
        },
        set.clone(),
    )
    .expect("game");
    g_wrong_round.public.round = 2;
    g_wrong_round.public.active_player = 0;
    g_wrong_round.public.players[0]
        .played_cards
        .push("T_AFTER_WORKER_ROUNDS".to_owned());
    g_wrong_round
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("day laborer round 2");
    assert_eq!(g_wrong_round.public.players[0].supply.grain, 0);

    // Round 1 + Forest -> does not fire (space mismatch).
    let mut g_wrong_space = Game::with_cards(
        Config {
            players: 2,
            seed: 11,
            ..Config::default()
        },
        set,
    )
    .expect("game");
    g_wrong_space.public.round = 1;
    g_wrong_space.public.active_player = 0;
    g_wrong_space.public.players[0]
        .played_cards
        .push("T_AFTER_WORKER_ROUNDS".to_owned());
    g_wrong_space
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("forest round 1");
    assert_eq!(g_wrong_space.public.players[0].supply.grain, 0);
}

#[test]
fn b134_is_registered_and_requires_three_plus_players() {
    let reg = build_default_registry().expect("default registry builds");
    assert!(
        reg.get_by_external("B134").is_some(),
        "B134 must be present in default registry"
    );
    let set_2p = card_set_for_game(2, true);
    let set_3p = card_set_for_game(3, true);
    let set_4p = card_set_for_game(4, true);
    assert!(
        set_2p.definition("B134").is_none(),
        "B134 is 3+/4p only and must be excluded from 2p games"
    );
    assert!(set_3p.definition("B134").is_some());
    assert!(set_4p.definition("B134").is_some());
}

#[test]
fn b134_stone_renovation_round_tiers_and_boundaries() {
    // Round 11 (and earlier): +3 food, +3 bonus points.
    for round in [1u8, 11] {
        let mut g = game_with_b134_in_play(round, House::Clay);
        g.apply(renovate_action())
            .expect("stone renovation succeeds");
        assert_eq!(g.public.players[0].house, House::Stone);
        assert_eq!(g.public.players[0].supply.food, 3, "round {round} food");
        assert_eq!(g.public.players[0].bonus_points, 3, "round {round} points");
    }

    // Round 12: +2 food, +2 bonus points.
    let mut g12 = game_with_b134_in_play(12, House::Clay);
    g12.apply(renovate_action())
        .expect("stone renovation round 12");
    assert_eq!(g12.public.players[0].house, House::Stone);
    assert_eq!(g12.public.players[0].supply.food, 2);
    assert_eq!(g12.public.players[0].bonus_points, 2);

    // Round 13: +1 food, +1 bonus point.
    let mut g13 = game_with_b134_in_play(13, House::Clay);
    g13.apply(renovate_action())
        .expect("stone renovation round 13");
    assert_eq!(g13.public.players[0].house, House::Stone);
    assert_eq!(g13.public.players[0].supply.food, 1);
    assert_eq!(g13.public.players[0].bonus_points, 1);

    // Round 14: 0 food, 0 bonus points.
    let mut g14 = game_with_b134_in_play(14, House::Clay);
    g14.apply(renovate_action())
        .expect("stone renovation round 14");
    assert_eq!(g14.public.players[0].house, House::Stone);
    assert_eq!(g14.public.players[0].supply.food, 0);
    assert_eq!(g14.public.players[0].bonus_points, 0);
}

#[test]
fn b134_clay_renovation_and_non_retroactive_play_grant_nothing() {
    // Wood -> Clay renovation in round 11 does not trigger B134.
    let mut g_clay = game_with_b134_in_play(11, House::Wood);
    g_clay
        .apply(renovate_action())
        .expect("clay renovation succeeds");
    assert_eq!(g_clay.public.players[0].house, House::Clay);
    assert_eq!(g_clay.public.players[0].supply.food, 0);
    assert_eq!(g_clay.public.players[0].bonus_points, 0);

    // Playing B134 when already living in a stone house is non-retroactive.
    let mut g_retro = game_with_card_in_seat0(3, 42, None, "B134");
    g_retro.public.round = 10;
    g_retro.public.players[0].house = House::Stone;
    g_retro.public.players[0].supply.food = 0;
    g_retro.public.players[0].bonus_points = 0;
    g_retro
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B134".to_owned(),
            },
        })
        .expect("playing B134 succeeds");
    assert_eq!(g_retro.public.players[0].supply.food, 0);
    assert_eq!(g_retro.public.players[0].bonus_points, 0);
}

#[test]
fn b038_is_playable_only_through_round_four() {
    let set = card_set_for_game(2, true);
    let card = set.definition("B038").expect("B038 in the 2p card set");
    let player = Player::new(0, 0);
    for round in 1..=14 {
        assert_eq!(
            can_play(&set, card, &player, round, 0),
            round <= 4,
            "B038 playability in round {round}"
        );
    }
}
