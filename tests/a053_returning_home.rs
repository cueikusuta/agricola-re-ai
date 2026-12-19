use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};

fn claypipe_game(additional_action_space_enabled: bool) -> Game {
    let mut set = card_set_for_game(2, true);
    let card = set
        .definitions
        .iter_mut()
        .find(|card| card.id == "A053")
        .unwrap();
    // Test-deck-only collector for the synthetic bank delivery below.
    card.effects
        .push(agricola_re_ai::cards::CardEffect::StartRoundCollectOwnRoundSpace);
    let mut minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "A053");
    let mut occupations = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "B094");
    let mut hands: Vec<Vec<String>> = Vec::new();
    for seat in 0..2 {
        let mut hand = Vec::new();
        if seat == 0 {
            hand.push("A053".to_owned());
            hand.push("B094".to_owned());
        }
        let missing_minors = 7 - usize::from(seat == 0);
        hand.extend(minors.by_ref().take(missing_minors).map(|c| c.id.clone()));
        hand.extend(
            occupations
                .by_ref()
                .take(7 - usize::from(seat == 0))
                .map(|c| c.id.clone()),
        );
        hands.push(hand);
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn work(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail }).unwrap();
}

#[test]
fn a053_rewards_seven_not_six_building_resources_and_replays() {
    for (second, reward, market_food) in [
        (Space::GrainSeeds, 0, 0),
        (Space::ClayPit, 2, 0),
        (Space::ResourceMarket, 2, 1),
    ] {
        let mut game = claypipe_game(second == Space::ResourceMarket);
        work(&mut game, Space::ClayPit, Detail::None);
        work(&mut game, Space::DayLaborer, Detail::None);
        work(
            &mut game,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A053".into(),
            },
        );
        work(&mut game, Space::Fishing, Detail::None);
        assert_eq!(game.public.round, 2);
        let own_food = game.public.players[0].supply.food;
        let other_food = game.public.players[1].supply.food;
        work(&mut game, Space::Forest, Detail::None);
        work(&mut game, Space::ReedBank, Detail::None);
        work(&mut game, second, Detail::None);
        assert_eq!(game.public.players[0].supply.food, own_food + market_food);
        work(&mut game, Space::Farmland, Detail::Plow { cell: 1 });
        assert_eq!(game.public.round, 3);
        assert_eq!(
            game.public.players[0].supply.food,
            own_food + market_food + reward
        );
        assert_eq!(game.public.players[1].supply.food, other_food);
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

#[test]
fn a053_current_net_ledger_loses_material_spent_inside_the_same_work() {
    use agricola_re_ai::model::{Good, Player};
    use agricola_re_ai::returning_home::ReturningHomeRoundLedger;

    let mut ledger = ReturningHomeRoundLedger::default();
    let mut start = Player::new(0, 0);
    start.supply.wood = 4;
    let mut after = start.clone();
    // The observable B094 Fencing action: receive two wood, spend four.
    after.supply.wood += 2;
    after.supply.wood -= 4;
    ledger.record_supply_delta(0, &start, &after);
    assert_eq!(ledger.work_phase_gains[0].get(&Good::Wood), None);
}

#[test]
fn a053_counts_b094_wood_even_when_fencing_spends_it() {
    use agricola_re_ai::model::Good;

    let mut game = claypipe_game(false);
    work(&mut game, Space::ClayPit, Detail::None);
    work(&mut game, Space::DayLaborer, Detail::None);
    work(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A053".into(),
        },
    );
    work(&mut game, Space::Fishing, Detail::None);

    work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "B094".into(),
        },
    );
    work(&mut game, Space::ReedBank, Detail::None);
    work(&mut game, Space::Forest, Detail::None);
    work(&mut game, Space::Fishing, Detail::None);

    work(&mut game, Space::GrainSeeds, Detail::None);
    work(&mut game, Space::ReedBank, Detail::None);
    work(&mut game, Space::ClayPit, Detail::None);
    work(&mut game, Space::Fishing, Detail::None);

    work(&mut game, Space::Forest, Detail::None);
    work(&mut game, Space::ReedBank, Detail::None);
    let before = game.public.players[0].supply.wood;
    work(
        &mut game,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![1]],
        },
    );
    assert_eq!(game.public.players[0].supply.wood, before - 2);
    let gains = &game.public.returning_home.work_phase_gains[0];
    assert_eq!(gains.get(&Good::Wood), Some(&6));
    assert_eq!(
        game.public.players[0]
            .supply
            .work_material_receipts
            .unwrap()[0],
        8
    );
    let saved = game.save_json().unwrap();
    let reloaded = Game::load_json(&saved).unwrap();
    assert_eq!(
        reloaded.public.players[0]
            .supply
            .work_material_receipts
            .unwrap()[0],
        8
    );
}

#[test]
fn a053_excludes_preparation_delivery_and_starts_fresh() {
    use agricola_re_ai::model::{Good, RoundSpacePayload};
    let mut game = claypipe_game(false);
    game.public.players[0].schedule_round_space_delivery(
        2,
        "A053",
        RoundSpacePayload::Good {
            good: Good::Stone,
            amount: 7,
        },
    );
    work(&mut game, Space::ClayPit, Detail::None);
    work(&mut game, Space::DayLaborer, Detail::None);
    work(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A053".into(),
        },
    );
    work(&mut game, Space::Fishing, Detail::None);
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.stone, 7);
    assert_eq!(
        game.public.players[0].supply.work_material_receipts,
        Some([0; 4])
    );
    work(&mut game, Space::Forest, Detail::None);
    assert_eq!(
        game.public.players[0].supply.work_material_receipts,
        Some([6, 0, 0, 0])
    );
}

#[test]
fn a053_excludes_goods_from_explicit_preparation_reservation() {
    use agricola_re_ai::model::{
        Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload,
    };
    use agricola_re_ai::pending::{PendingResolution, Transition};
    let mut game = claypipe_game(false);
    game.public.players[0]
        .schedule_round_space_grant_action(
            1,
            2,
            "A053",
            RoundSpacePayload::Good {
                good: Good::Stone,
                amount: 7,
            },
            RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::MinorImprovement],
            },
        )
        .unwrap();
    work(&mut game, Space::ClayPit, Detail::None);
    work(&mut game, Space::DayLaborer, Detail::None);
    work(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A053".into(),
        },
    );
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(game.public.round, 2);
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry: 0,
        detail: None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.stone, 7);
    assert_eq!(
        game.public.players[0].supply.work_material_receipts,
        Some([0; 4])
    );
    assert!(game
        .public
        .returning_home
        .preparation_receipts_baseline
        .is_empty());
}

#[test]
fn a053_public_receipt_tracking_does_not_identify_hidden_hand() {
    let game = claypipe_game(false);
    assert!(game.cards.hands[0].iter().any(|id| id == "A053"));
    assert!(!game.cards.hands[1].iter().any(|id| id == "A053"));
    for seat in 0..2 {
        let view = game.observation(seat).unwrap();
        assert!(view
            .public
            .players
            .iter()
            .all(|p| p.supply.work_material_receipts == Some([0; 4])));
    }
    let no_cards = Game::new(game.config.clone());
    assert!(no_cards
        .observation(0)
        .unwrap()
        .public
        .players
        .iter()
        .all(|p| p.supply.work_material_receipts.is_none()));
}
