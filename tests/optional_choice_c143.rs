//! C143 石買い付け人 (Stone Buyer): the printed on-play purchase (1 food for
//! exactly 2 stone) is optional and is offered to the human as a SpendResource
//! decision rather than being forced whenever the owner can pay.

use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn c143_game(food: u32) -> Game {
    let set = card_set_for_game(3, true);
    assert!(set.definition("C143").is_some());
    let mut game = Game::with_cards(
        Config {
            players: 3,
            seed: 143,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "C143");
    }
    game.cards.undealt.retain(|id| id != "C143");
    game.public.active_player = 0;
    game.cards.hands[0].push("C143".into());
    game.public.players[0].supply.food = food;
    game.public.players[0].supply.stone = 0;
    game
}

fn play_c143() -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C143".into(),
        },
    }
}

#[test]
fn c143_on_play_purchase_is_optional_and_accepts() {
    let mut game = c143_game(1);
    let result = game
        .apply_with_decisions(play_c143())
        .expect("C143 play starts");
    let Transition::Paused(offer) = result else {
        panic!("the affordable on-play purchase must be offered, got {result:?}");
    };
    let PendingKind::SpendResource {
        source_card,
        options,
        optional,
    } = &offer.kind
    else {
        panic!("expected a SpendResource offer, got {:?}", offer.kind);
    };
    assert_eq!(source_card, "C143");
    assert!(*optional, "the printed purchase may be declined");
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].costs, vec![(Good::Food, 1)]);
    assert_eq!(options[0].gain_goods, vec![(Good::Stone, 2)]);
    game.resolve_pending_and_resume(PendingResolution::SpendResource {
        option_index: Some(0),
    })
    .expect("accepting the purchase resolves");
    assert!(game.pending.is_none());
    let player = &game.public.players[0];
    assert_eq!(player.supply.food, 0);
    assert_eq!(player.supply.stone, 2);
}

#[test]
fn c143_on_play_purchase_can_be_declined() {
    let mut game = c143_game(1);
    let result = game
        .apply_with_decisions(play_c143())
        .expect("C143 play starts");
    assert!(matches!(result, Transition::Paused(_)));
    game.resolve_pending_and_resume(PendingResolution::SpendResource { option_index: None })
        .expect("declining resolves");
    assert!(game.pending.is_none());
    let player = &game.public.players[0];
    assert_eq!(player.supply.food, 1);
    assert_eq!(player.supply.stone, 0);
}
