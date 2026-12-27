#[path = "support/card_deal.rs"]
mod card_deal;

use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Game, RoundCard, Space};
use card_deal::game_with_explicit_cards;

#[test]
fn b023_owner_can_use_round_14_action_space_before_it_reaches_the_board() {
    let mut game: Game = game_with_explicit_cards(2, 23, 0, &[&["B023"], &[]]);

    assert_eq!(game.public.active_player, 0);
    assert!(
        !game.available_spaces().contains(&Space::FarmRedevelopment),
        "the round 14 space is not available before B023 is played"
    );

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B023".into(),
        },
    })
    .expect("B023 is playable in round 1");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B023"));
    assert_eq!(game.public.active_player, 1);

    assert!(
        !game.available_spaces().contains(&Space::FarmRedevelopment),
        "before round 14 only the owner may use the revealed card"
    );

    game.public.active_player = 0;
    assert!(
        game.available_spaces().contains(&Space::FarmRedevelopment),
        "the B023 owner may use the round 14 space early"
    );

    game.public.round = 14;
    game.public.revealed.push(RoundCard::FarmRedevelopment);
    game.public.active_player = 1;
    assert!(
        game.available_spaces().contains(&Space::FarmRedevelopment),
        "round 14 puts the card on the board for every player"
    );
}

#[test]
fn b023_owner_early_farm_redevelopment_action_validates() {
    let mut game: Game = game_with_explicit_cards(2, 23, 0, &[&["B023"], &[]]);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B023".into(),
        },
    })
    .expect("B023 is playable in round 1");
    {
        let player = &mut game.public.players[0];
        player.supply.wood = 10;
        player.supply.clay = 10;
        player.supply.reed = 10;
        player.supply.stone = 10;
    }
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::FarmRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("the B023 owner may use the early round-14 action space");
    assert!(game.public.used.contains(&Space::FarmRedevelopment));
}
