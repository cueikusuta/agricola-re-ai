//! A063 オランダ式風車 (Dutch Windmill) scenario tests。
//!
//! 印刷本文（`data/bga-card-base-ledger.csv` の `card_text`）は
//! 「収穫のすぐ後のラウンドで『パンを焼く』のアクションを行うたびに、
//! 追加で食料3を得る。」です。`data/bga-card-specs/A063.json` は
//! cost wood2+stone2 / points 2 / trigger `after_bake_bread` /
//! condition `round_after_harvest` / gain food 3 を記録しています。
//! 実装は `src/cards/presets.rs` の
//! `CardEffect::AfterHarvestBakeGain { amount: 3 }` と
//! `src/card_events/dispatch.rs` の `dispatch_after_harvest_bake` です。
//!
//! `HARVEST_ROUNDS = [4, 7, 9, 11, 13, 14]` のため、発動ウィンドウは
//! 収穫の直後のラウンド [5, 8, 10, 12, 14] です（第15ラウンドは存在しない）。

use crate::cards::{verified_extra_simple_cards, CardEffect, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Improvement, Player, RoundCard, Space};
use crate::pending::{PendingDecision, Transition};
use std::collections::{BTreeMap, BTreeSet};

const A063: &str = "A063";

fn a063_set() -> CardSet {
    CardSet {
        definitions: verified_extra_simple_cards(),
    }
}

/// 本番 dispatcher（`dispatch_after_harvest_bake`）を1回実行する。
fn dispatch_bake(set: &CardSet, actor: usize, players: &mut [Player], round: u8) {
    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let used = BTreeSet::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    crate::card_events::dispatch_after_harvest_bake(
        set,
        actor,
        &mut cards,
        players,
        &mut market,
        &mut well,
        round,
        &used,
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .expect("dispatch_after_harvest_bake must succeed");
}

/// A063 を手札に持つ2人ゲームを作り、`target_round` まで実ラウンドで進める。
/// 現在のラウンドカードは「穀物活用」に固定し、プレイヤー0が焼成可能な
/// 状態（かまど2・小麦1）かつ A063 のコスト（木2・石2）を用意する。
fn a063_engine_game(target_round: u8) -> Game {
    let set = crate::cards::verified_basic_card_set(2).expect("verified 2p set");
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    assert!(minors.iter().any(|id| id == A063));
    minors.retain(|id| id != A063);
    let mut seat0_minors = vec![A063.to_string()];
    seat0_minors.extend(minors.iter().take(6).cloned());
    let seat1_minors: Vec<String> = minors.iter().skip(6).take(7).cloned().collect();
    let seat0_occupations: Vec<String> = occupations.iter().take(7).cloned().collect();
    let seat1_occupations: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
    assert_eq!(seat0_minors.len(), 7);
    assert_eq!(seat1_minors.len(), 7);
    assert_eq!(seat0_occupations.len(), 7);
    assert_eq!(seat1_occupations.len(), 7);
    let hands = vec![
        [seat0_minors, seat0_occupations].concat(),
        [seat1_minors, seat1_occupations].concat(),
    ];
    let config = Config {
        players: 2,
        seed: 0xA063,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("A063 engine game");
    while game.public.round < target_round {
        game.start_round().expect("round start must succeed");
    }
    game.public.revealed[usize::from(target_round - 1)] = RoundCard::GrainUtilization;
    // A physical major improvement has exactly one location, so the fireplace
    // leaves the market when it enters player 0's table.
    game.public
        .improvement_market
        .retain(|item| *item != Improvement::Fireplace2);
    let p = &mut game.public.players[0];
    p.improvements.push(Improvement::Fireplace2);
    p.supply.grain = 1;
    p.supply.food = 0;
    p.supply.wood = 2;
    p.supply.stone = 2;
    game
}

/// Player 0 is the actor for the next work action. A completed placement
/// advances the seat, so a scenario that acts twice for the same seat resets
/// the active player explicitly.
fn act_as_player0(game: &mut Game) {
    game.public.active_player = 0;
}

fn play_a063(game: &mut Game) {
    act_as_player0(game);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: A063.to_string(),
            },
        })
        .expect("playing A063 must succeed");
    assert_eq!(transition, Transition::Completed);
}

fn bake_bread(game: &mut Game) {
    act_as_player0(game);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .expect("bake bread must succeed");
    assert_eq!(transition, Transition::Completed);
}

#[test]
fn a063_definition_matches_printed_text_and_spec() {
    let set = a063_set();
    let card = set.definition(A063).expect("A063 definition");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 2), (Good::Stone, 2)]);
    assert_eq!(card.points, 2);
    assert_eq!(card.effects.len(), 1);
    assert!(matches!(
        card.effects[0],
        CardEffect::AfterHarvestBakeGain { amount: 3 }
    ));
}

#[test]
fn a063_grants_three_food_once_per_bake_in_the_window() {
    let set = a063_set();
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push(A063.to_string());
    dispatch_bake(&set, 0, &mut players, 5);
    assert_eq!(players[0].supply.food, 3);
    // 「行うたびに」: 同じラウンドの2回目のパン焼きでも再び得る。
    dispatch_bake(&set, 0, &mut players, 5);
    assert_eq!(players[0].supply.food, 6);
}

#[test]
fn a063_window_boundary_rounds() {
    let set = a063_set();
    for round in [5u8, 8, 10, 12, 14] {
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push(A063.to_string());
        dispatch_bake(&set, 0, &mut players, round);
        assert_eq!(
            players[0].supply.food, 3,
            "round {round} is right after a harvest"
        );
    }
    for round in [1u8, 2, 3, 4, 6, 7, 9, 11, 13] {
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push(A063.to_string());
        dispatch_bake(&set, 0, &mut players, round);
        assert_eq!(
            players[0].supply.food, 0,
            "round {round} is not right after a harvest"
        );
    }
}

#[test]
fn a063_only_the_owner_benefits() {
    let set = a063_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push(A063.to_string());
    dispatch_bake(&set, 1, &mut players, 5);
    assert_eq!(players[0].supply.food, 0, "owner is not the actor");
    assert_eq!(players[1].supply.food, 0, "actor without the card");
}

#[test]
fn a063_engine_play_pays_wood2_stone2_and_scores_two_points() {
    let mut game = a063_engine_game(1);
    play_a063(&mut game);
    let p = &game.public.players[0];
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.stone, 0);
    assert_eq!(p.card_points, 2);
    assert!(p.played_cards.iter().any(|id| id == A063));
    assert!(!game.cards.hands[0].iter().any(|id| id == A063));
}

#[test]
fn a063_engine_play_is_rejected_without_the_full_cost() {
    let mut game = a063_engine_game(1);
    game.public.players[0].supply.wood = 1;
    let err = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: A063.to_string(),
            },
        })
        .expect_err("A063 must not be playable with only 1 wood");
    assert!(!err.is_empty());
    let p = &game.public.players[0];
    assert_eq!(p.supply.wood, 1);
    assert_eq!(p.supply.stone, 2);
    assert_eq!(p.card_points, 0);
    assert!(game.cards.hands[0].iter().any(|id| id == A063));
    assert!(!p.played_cards.iter().any(|id| id == A063));
}

#[test]
fn a063_engine_bake_in_round_five_grants_three_food() {
    let mut game = a063_engine_game(5);
    play_a063(&mut game);
    bake_bread(&mut game);
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 5, "2 from Fireplace2 + 3 from A063");
}

#[test]
fn a063_engine_bake_in_round_six_grants_nothing() {
    let mut game = a063_engine_game(6);
    play_a063(&mut game);
    bake_bread(&mut game);
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "only the Fireplace2 bake, no A063 bonus"
    );
}

#[test]
fn a063_engine_card_played_after_the_bake_is_not_retroactive() {
    let mut game = a063_engine_game(5);
    bake_bread(&mut game);
    assert_eq!(game.public.players[0].supply.food, 2);
    play_a063(&mut game);
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "the earlier bake must not be re-evaluated"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == A063));
}

#[test]
fn a063_engine_non_bake_action_in_the_window_grants_nothing() {
    let mut game = a063_engine_game(5);
    play_a063(&mut game);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest must succeed");
    assert_eq!(transition, Transition::Completed);
    assert_eq!(game.public.players[0].supply.food, 0);
}
