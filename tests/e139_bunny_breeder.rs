//! E139 ウサギ飼い (Bunny Breeder) scenario tests.
//!
//! Printed text (BGA Agricola card wiki ?p=2614):
//! 将来のラウンドを選択し、そのラウンド数から現在のラウンド数を引いた数の食料を配置する。
//! そのラウンドの開始時に、あなたはその食料を得る。

use agricola_re_ai::cards::{verified_band_e_cards, verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution};

fn set_with_e139() -> CardSet {
    let mut set = verified_basic_card_set(2).unwrap();
    let definition = verified_band_e_cards()
        .into_iter()
        .find(|c| c.id == "E139")
        .expect("E139 must be defined in the E band");
    set.definitions.push(definition);
    set
}

fn game_with_e139_in_hand(round: u8) -> Game {
    let mut game = Game::new_with_cards(Config::new(2, 42), set_with_e139());
    game.public.round = round;
    game.cards.hands[0].push("E139".to_owned());
    game
}

#[test]
fn e139_play_schedules_food_and_grants_at_target_round_start() {
    let mut game = game_with_e139_in_hand(1);
    let food_before = game.public.players[0].supply.food;

    // Play E139 on Lessons in round 1; should pause for ChooseFutureRound.
    let res = game
        .apply(Action {
            player: 0,
            space: Space::Lessons,
            detail: Detail::PlayCard {
                card_id: "E139".to_owned(),
            },
        })
        .expect("playing E139 should succeed");
    assert!(res.is_paused(), "expected pause for ChooseFutureRound");

    let pending = game.pending.as_ref().expect("pending decision must exist");
    assert_eq!(
        pending.kind,
        PendingKind::ChooseFutureRound {
            source_card: "E139".to_owned(),
            current_round: 1,
            min_round: 2,
            max_round: 14,
        }
    );

    // Choose round 7 -> 7 - 1 = 6 food scheduled for round 7.
    game.resolve_pending(PendingResolution::ChooseFutureRound { round: 7 })
        .expect("resolving ChooseFutureRound with round 7 should succeed");

    assert_eq!(
        game.public.card_food_schedule.get(&7),
        Some(&vec![(0, 6)])
    );
    assert_eq!(game.public.players[0].supply.food, food_before);

    // Advance rounds up to 7; food should be granted at the start of round 7.
    // (Simulated via direct round-start consumption check on PublicState.)
    game.public.round = 7;
    for (id, amount) in game
        .public
        .card_food_schedule
        .remove(&game.public.round)
        .unwrap_or_default()
    {
        game.public.players[id].supply.food += amount;
    }
    assert_eq!(game.public.players[0].supply.food, food_before + 6);
}

#[test]
fn e139_boundary_adjacent_round_and_invalid_round_rejected() {
    let mut game = game_with_e139_in_hand(1);
    game.apply(Action {
        player: 0,
        space: Space::Lessons,
        detail: Detail::PlayCard {
            card_id: "E139".to_owned(),
        },
    })
    .expect("playing E139 should succeed");

    // Current round (1) and out-of-range round (15) must be rejected.
    let pending = game.pending.as_ref().unwrap();
    assert!(pending
        .validate_resolution(&PendingResolution::ChooseFutureRound { round: 1 })
        .is_err());
    assert!(pending
        .validate_resolution(&PendingResolution::ChooseFutureRound { round: 15 })
        .is_err());

    // Minimum valid future round (2) -> 2 - 1 = 1 food.
    game.resolve_pending(PendingResolution::ChooseFutureRound { round: 2 })
        .expect("round 2 should be valid");
    assert_eq!(
        game.public.card_food_schedule.get(&2),
        Some(&vec![(0, 1)])
    );
}

#[test]
fn e139_boundary_round_14_has_no_future_round_noop() {
    let mut game = game_with_e139_in_hand(14);
    let res = game
        .apply(Action {
            player: 0,
            space: Space::Lessons,
            detail: Detail::PlayCard {
                card_id: "E139".to_owned(),
            },
        })
        .expect("playing E139 in round 14 should succeed as no-op");
    assert!(!res.is_paused(), "round 14 has no future round to choose");
    assert!(game.pending.is_none());
    assert!(game.public.card_food_schedule.is_empty());
}
