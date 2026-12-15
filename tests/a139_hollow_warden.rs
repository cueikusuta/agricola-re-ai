//! A139's real occupation play, its Fireplace choice, and Hollow reward.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail, PurchaseMode};
use agricola_re_ai::model::{Config, Game, Good, Improvement, Space};
use agricola_re_ai::on_play_real_actions::{OnPlayRealActionChoice, OnPlayRealActionGrant};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn game_with_a139(players: usize) -> Game {
    let config = Config {
        players,
        seed: 2,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(players, true);
    let mut occupations = vec!["A139".to_owned()];
    occupations.extend(
        set.definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "A139")
            .map(|card| card.id.clone()),
    );
    let minors: Vec<_> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    let hands = (0..players)
        .map(|seat| {
            occupations[seat * 7..(seat + 1) * 7]
                .iter()
                .chain(&minors[seat * 7..(seat + 1) * 7])
                .cloned()
                .collect()
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap()
}

fn take(game: &mut Game, spaces: &[Space]) {
    for &space in spaces {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
}

fn lessons() -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A139".into(),
        },
    }
}

fn restored(game: &Game) -> Game {
    let replayed = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(game.state_hash(), replayed.state_hash());
    assert_eq!(game.log.events, replayed.log.events);
    replayed
}

#[test]
fn a139_can_be_dealt_only_at_three_or_four_players() {
    assert!(card_set_for_game(2, true).definition("A139").is_none());
    for players in [3, 4] {
        let game = game_with_a139(players);
        assert!(game.cards.hands[0].iter().any(|id| id == "A139"));
        assert_eq!(game.cards.hands[0].len(), 14);
    }
}

#[test]
fn a139_pauses_lessons_for_a_fireplace_and_the_choice_replays() {
    let mut game = game_with_a139(3);
    // Three legitimate clay pickups ensure both Fireplaces are payable.
    take(
        &mut game,
        &[
            Space::Hollow,
            Space::Forest,
            Space::Grove,
            Space::ClayPit,
            Space::ReedBank,
            Space::DayLaborer,
            Space::ClayPit,
            Space::Forest,
            Space::Grove,
        ],
    );
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.clay, 3);
    let workers = game.public.workers_placed[0];
    let grant = OnPlayRealActionGrant::for_card("A139").unwrap();
    assert!(!game.can_execute_on_play_real_action(0, &grant));
    let Transition::Paused(pending) = game.apply_with_decisions(lessons()).unwrap() else {
        panic!("Lessons must offer a payable Fireplace purchase");
    };
    assert_eq!(pending.player, 0);
    let PendingKind::ImprovementAction {
        source_card,
        available_improvements,
        ..
    } = &pending.kind
    else {
        panic!("unexpected decision: {:?}", pending.kind);
    };
    assert_eq!(source_card, "A139");
    assert_eq!(
        available_improvements
            .iter()
            .map(|o| (o.improvement_id.as_str(), o.cost[&Good::Clay]))
            .collect::<Vec<_>>(),
        vec![
            (Improvement::Fireplace2.id(), 2),
            (Improvement::Fireplace3.id(), 3)
        ]
    );
    assert!(game.can_execute_on_play_real_action(0, &grant));
    assert!(!game.can_execute_on_play_real_action(1, &grant));
    assert_eq!(game.public.workers_placed[0], workers);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A139"));
    let before_invalid_choice = game.save_json().unwrap();
    for (improvement, mode) in [
        (Improvement::Hearth4, PurchaseMode::Pay),
        (
            Improvement::Fireplace3,
            PurchaseMode::Exchange(Improvement::Fireplace2),
        ),
    ] {
        assert!(game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::BuildMajor { improvement, mode },
            )
            .is_err());
        assert!(game.save_json().unwrap() == before_invalid_choice);
    }
    let mut cheap = restored(&game);
    assert_eq!(cheap.pending(), game.pending());
    cheap
        .resolve_pending_and_resume(PendingResolution::ImprovementAction {
            improvement_index: 0,
        })
        .unwrap();
    assert_eq!(cheap.public.players[0].supply.clay, 1);
    assert_eq!(
        cheap.public.players[0].improvements,
        [Improvement::Fireplace2]
    );
    restored(&cheap);

    game.execute_on_play_real_action(
        0,
        &grant,
        OnPlayRealActionChoice::BuildMajor {
            improvement: Improvement::Fireplace3,
            mode: PurchaseMode::Pay,
        },
    )
    .unwrap();
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(
        game.public.players[0].improvements,
        [Improvement::Fireplace3]
    );
    assert!(!game
        .public
        .improvement_market
        .contains(&Improvement::Fireplace3));
    assert!(game
        .public
        .improvement_market
        .contains(&Improvement::Fireplace2));
    assert_eq!(game.public.workers_placed[0], workers + 1);
    assert!(!game.can_execute_on_play_real_action(0, &grant));
    restored(&game);
}

#[test]
fn a139_does_not_pause_if_unaffordable_and_only_rewards_its_own_hollow() {
    let mut game = game_with_a139(3);
    game.apply(lessons()).unwrap();
    assert!(!game.has_pending());
    assert!(game.public.players[0].improvements.is_empty());
    let before = game.public.players[0].supply.food;
    let visitor_food = game.public.players[1].supply.food;
    take(&mut game, &[Space::Hollow, Space::Forest, Space::Grove]);
    assert_eq!(game.public.players[0].supply.food, before);
    assert_eq!(game.public.players[1].supply.food, visitor_food);
    take(&mut game, &[Space::ReedBank, Space::DayLaborer]);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.round, 2);
    take(&mut game, &[Space::Hollow]);
    assert_eq!(game.public.players[0].supply.food, before + 1);
    restored(&game);
}

#[test]
fn a139_no_market_stock_does_not_prevent_occupation_play() {
    let mut game = game_with_a139(4);
    // The market setup represents the other two players having bought both
    // Fireplaces. Give the actor ample clay to isolate market availability.
    game.public.players[0].supply.clay = 5;
    for (seat, item) in [(1, Improvement::Fireplace2), (2, Improvement::Fireplace3)] {
        game.public.improvement_market.retain(|i| *i != item);
        game.public.players[seat].improvements.push(item);
    }
    assert!(matches!(
        game.apply_with_decisions(lessons()).unwrap(),
        Transition::Completed
    ));
    assert!(game.public.players[0].improvements.is_empty());
    assert_eq!(game.public.players[0].supply.clay, 5);
}

#[test]
fn a139_uses_the_normal_substituted_major_payment() {
    use agricola_re_ai::model::{CostSubstitutionRule, CostSubstitutionScope};
    let mut game = game_with_a139(3);
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.food = 2;
    game.public.players[0]
        .cost_substitutions
        .push(CostSubstitutionRule {
            scope: CostSubstitutionScope::ImprovementCost,
            material_from: Good::Clay,
            material_to: Good::Food,
            max_per_action: Some(1),
        });
    let Transition::Paused(decision) = game.apply_with_decisions(lessons()).unwrap() else {
        panic!("the substitution makes exactly one Fireplace affordable");
    };
    let PendingKind::ImprovementAction {
        available_improvements,
        ..
    } = decision.kind
    else {
        panic!("expected Fireplace decision");
    };
    assert_eq!(available_improvements.len(), 1);
    let option = &available_improvements[0];
    assert_eq!(option.improvement_id, Improvement::Fireplace2.id());
    assert_eq!(option.cost[&Good::Clay], 1);
    assert_eq!(option.cost[&Good::Food], 1);
    game.resolve_pending_and_resume(PendingResolution::ImprovementAction {
        improvement_index: 0,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.food, 1);
}

#[test]
fn a139_headless_four_player_game_buys_the_payable_fireplace() {
    let mut game = game_with_a139(4);
    take(
        &mut game,
        &[Space::Hollow, Space::Forest, Space::Grove, Space::ReedBank],
    );
    assert_eq!(game.public.players[0].supply.clay, 2);
    game.apply(lessons()).unwrap();
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(
        game.public.players[0].improvements,
        [Improvement::Fireplace2]
    );
    assert_eq!(game.public.workers_placed[0], 2);
    restored(&game);
}
