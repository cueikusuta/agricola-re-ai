use agricola_re_ai::card_field::{
    register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
};
use agricola_re_ai::cards::{can_play, card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{neighbors, Config, Crop, Game, Player, Space, Tile};

fn play(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail }).unwrap();
}

fn await_owner(game: &mut Game, round: u8) {
    while game.public.round < round || game.public.active_player != 0 {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::GrainSeeds,
            Space::ReedBank,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .unwrap();
        play(game, space, Detail::None);
    }
}

fn normally_sown_board() -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["C014".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C014");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 17,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (round, cell) in [(1, 2), (2, 3), (3, 4)] {
        await_owner(&mut game, round);
        play(&mut game, Space::Farmland, Detail::Plow { cell });
        await_owner(&mut game, round);
        let space = if round < 3 {
            Space::GrainSeeds
        } else {
            Space::Forest
        };
        play(&mut game, space, Detail::None);
    }
    await_owner(&mut game, 4);
    play(
        &mut game,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: [2, 3]
                .into_iter()
                .map(|cell| Plant {
                    cell,
                    crop: Crop::Grain,
                    extra: false,
                })
                .collect(),
            bake: 0,
        },
    );
    await_owner(&mut game, 4);
    game
}

#[test]
fn c014_requires_three_wheat_fields_and_then_waives_reed_in_live_play() {
    let mut game = normally_sown_board();
    let choice = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C014".into(),
        },
    };
    let offered = |game: &Game| {
        can_play(
            &game.card_set,
            game.card_set.definition("C014").unwrap(),
            &game.public.players[0],
            game.public.round,
            0,
        )
    };

    let mut stone = game.clone();
    // Fixture for C006's stone on the otherwise empty third farm field.
    stone.public.players[0].farm[4].field_stones = 1;
    let before = stone.state_hash();
    let stone_result = (
        offered(&stone),
        stone.apply(choice.clone()).is_ok(),
        stone.state_hash() == before,
    );

    // Fixture for a card that actually declares one wheat field.
    let owner = &mut game.public.players[0];
    register_card_field(owner, CardFieldSpec::standard("card-wheat")).unwrap();
    resow_card_field_free(owner, "card-wheat", 0, CardFieldCrop::Grain).unwrap();
    let wheat_result = (offered(&game), game.apply(choice).is_ok());
    assert_eq!(
        (stone_result, wheat_result),
        ((false, false, true), (true, true))
    );
    assert_eq!(game.public.players[0].card_points, 1);
    await_owner(&mut game, 5);
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.reed, 0);
    assert!(owner.supply.wood >= 5);
    let before_wood = owner.supply.wood;
    let cell = owner
        .farm
        .iter()
        .enumerate()
        .position(|(cell, plot)| {
            matches!(plot.tile, Tile::Empty)
                && !plot.stable
                && neighbors(cell)
                    .iter()
                    .any(|&i| matches!(owner.farm[i].tile, Tile::Room))
        })
        .unwrap();
    play(
        &mut game,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![cell],
            stables: vec![],
        },
    );
    let owner = &game.public.players[0];
    assert!(matches!(owner.farm[cell].tile, Tile::Room));
    assert_eq!((owner.supply.wood, owner.supply.reed), (before_wood - 5, 0));
}

#[test]
fn b045_counts_a_declared_vegetable_field_but_not_a_stone_marker() {
    let deck = card_set_for_game(2, true);
    let card = deck.definition("B045").unwrap();
    let mut p = Player::new(0, 2);
    p.supply.wood = 1;
    p.supply.vegetable = 9;
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    p.farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[3].field_stones = 1;
    assert!(!can_play(&deck, card, &p, 1, 0));
    register_card_field(&mut p, CardFieldSpec::standard("card-vegetable")).unwrap();
    resow_card_field_free(&mut p, "card-vegetable", 0, CardFieldCrop::Vegetable).unwrap();
    assert!(can_play(&deck, card, &p, 1, 0));
}
