//! #833 / B080 Hard Porcelain. Use ordinary placement and free-action APIs.
#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, AnytimePayload, Detail, FreeAction};
use agricola_re_ai::model::{Config, Game, Good, Space};
use harness::Scenario;

fn exchange(tier: u8) -> FreeAction {
    FreeAction::CardAnytime {
        card_id: "B080".into(),
        effect_index: 0,
        payload: AnytimePayload::RateMix(vec![(tier, 1)]),
    }
}

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

// A real R6 position. The owner collected five clay across five rounds and
// paid the printed clay to play B080. No direct mutations of the board or hand.
fn owner_turn() -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["B080".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B080");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 80,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for _ in 1..=4 {
        for space in [
            Space::ClayPit,
            Space::Fishing,
            Space::DayLaborer,
            Space::Forest,
        ] {
            game.apply(work(space)).unwrap();
        }
    }
    game.apply(work(Space::ClayPit)).unwrap();
    game.apply(work(Space::Fishing)).unwrap();
    assert_eq!(game.public.players[0].supply.clay, 5);
    let before = game.save_json().unwrap();
    assert!(game.apply_free(0, exchange(0)).is_err());
    assert_eq!(game.save_json().unwrap(), before);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B080".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.clay, 4);
    assert!(game.legal_anytime_actions(0).is_empty());
    assert!(game.apply_free(0, exchange(0)).is_err());
    assert!(game.apply_free(1, exchange(0)).is_err());
    game.apply(work(Space::Forest)).unwrap();
    assert_eq!(game.public.round, 6);
    assert_eq!(game.public.active_player, 0);
    game
}

#[test]
fn b080_cost_owner_only_and_individual_player_counts() {
    for n in 2..=4 {
        assert!(card_set_for_game(n, false).definition("B080").is_none());
        let mut s = Scenario::new(n);
        s.give_hand_card(0, "B080");
        let before = s.game.save_json().unwrap();
        assert!(s.play_minor("B080").is_err());
        assert_eq!(s.game.save_json().unwrap(), before);
        s.set_good(0, Good::Clay, 3).set_good(1, Good::Clay, 4);
        s.play_minor("B080").unwrap();
        assert_eq!(s.good(0, Good::Clay), 2);
        assert_eq!(s.game.public.active_player, 1);
        let before = s.game.save_json().unwrap();
        // Neither a non-active owner nor the active opponent may trade.
        for actor in [0, 1] {
            assert!(s.game.legal_anytime_actions(actor).is_empty());
            assert!(s.game.apply_free(actor, exchange(0)).is_err());
            assert_eq!(s.game.save_json().unwrap(), before);
        }
        for space in [Space::Forest, Space::Fishing, Space::DayLaborer]
            .into_iter()
            .take(n - 1)
        {
            s.game.apply(work(space)).unwrap();
        }
        assert_eq!(s.game.legal_anytime_actions(0), vec![exchange(0)]);
        s.game.apply_free(0, exchange(0)).unwrap();
        assert_eq!((s.good(0, Good::Clay), s.good(0, Good::Stone)), (0, 1));
    }
}

#[test]
fn b080_real_play_three_rates_repeat_without_workers_and_replay() {
    let start = owner_turn();
    assert_eq!(
        start.legal_anytime_actions(0),
        vec![exchange(0), exchange(1), exchange(2)]
    );
    for (tier, clay, stone) in [(0, 2, 1), (1, 1, 2), (2, 0, 3)] {
        let mut g = start.clone();
        g.apply_free(0, exchange(tier)).unwrap();
        let p = &g.public.players[0];
        assert_eq!((p.supply.clay, p.supply.stone), (clay, stone));
        if clay == 2 {
            assert_eq!(g.legal_anytime_actions(0), vec![exchange(0)]);
            g.apply_free(0, exchange(0)).unwrap();
            let p = &g.public.players[0];
            assert_eq!((p.supply.clay, p.supply.stone), (0, 2));
        }
        assert_eq!(g.public.active_player, start.public.active_player);
        assert_eq!(g.public.workers_placed, start.public.workers_placed);
        assert_eq!(g.public.players[1], start.public.players[1]);
        assert!(g.legal_anytime_actions(0).is_empty());
        let saved = g.save_json().unwrap();
        assert!(g.apply_free(0, exchange(0)).is_err());
        assert_eq!(g.save_json().unwrap(), saved);
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
        let replay = Game::replay_with_setup_and_start_player(
            g.config.clone(),
            g.card_set.as_ref().clone(),
            g.log.initial_hands.clone(),
            g.log.initial_start_player_override,
            &g.log.events,
        )
        .unwrap();
        assert_eq!(replay.state_hash(), g.state_hash());
        g.apply(work(Space::DayLaborer)).unwrap();
    }
}

#[test]
fn b080_invalid_tier_and_batch_are_atomic() {
    let mut g = owner_turn();
    let saved = g.save_json().unwrap();
    for payload in [
        AnytimePayload::Quantity(0),
        AnytimePayload::Quantity(2),
        AnytimePayload::RateMix(vec![]),
        AnytimePayload::RateMix(vec![(3, 1)]),
        AnytimePayload::RateMix(vec![(0, 0)]),
        AnytimePayload::RateMix(vec![(0, 2)]),
        AnytimePayload::RateMix(vec![(0, 1), (0, 1)]),
        AnytimePayload::RateMix(vec![(0, 1), (1, 1)]),
    ] {
        assert!(g
            .apply_free(
                0,
                FreeAction::CardAnytime {
                    card_id: "B080".into(),
                    effect_index: 0,
                    payload
                }
            )
            .is_err());
        assert_eq!(g.save_json().unwrap(), saved);
    }
}
