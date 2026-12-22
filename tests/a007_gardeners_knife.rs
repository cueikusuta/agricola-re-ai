use agricola_re_ai::card_field::{
    register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
};
use agricola_re_ai::cards::{card_set_for_game, CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, Space, Tile};

fn start(players: usize, seat: usize) -> Game {
    let cards = card_set_for_game(players, true);
    let a007 = cards
        .definition("A007")
        .expect("default pool includes A007");
    assert_eq!(a007.post_play, PostPlayDestination::LeftNeighborHand);
    let mut hands = vec![vec![]; players];
    hands[seat].push("A007".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut source = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A007");
        for (player, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(player == seat && kind == CardKind::MinorImprovement);
            hand.extend(source.by_ref().take(7 - reserved).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 7,
            additional_action_space_enabled: false,
        },
        cards,
        hands,
        seat,
    )
    .unwrap()
}

fn play() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A007".into(),
        },
    }
}

#[test]
fn a007_rewards_only_owners_nonempty_farm_and_card_fields() {
    let mut game = start(2, 0);
    let player = &mut game.public.players[0];
    player.supply.wood = 1;
    player.supply.grain = 5;
    player.supply.vegetable = 3;
    for (cell, crop, remaining) in [
        (2, Some(Crop::Grain), 3),
        (3, Some(Crop::Grain), 1),
        (4, Some(Crop::Vegetable), 2),
        (7, None, 0),
    ] {
        player.farm[cell].tile = Tile::Field { crop, remaining };
    }
    for (spec, crop) in [
        (
            CardFieldSpec::standard("test-virtual-grain"),
            CardFieldCrop::Grain,
        ),
        (
            CardFieldSpec::vegetable_only("test-virtual-vegetable"),
            CardFieldCrop::Vegetable,
        ),
        (
            CardFieldSpec::wood_like_grain("test-virtual-wood", 2, 2),
            CardFieldCrop::Wood,
        ),
    ] {
        let id = spec.card_id.clone();
        register_card_field(player, spec).unwrap();
        resow_card_field_free(player, &id, 0, crop).unwrap();
    }
    register_card_field(player, CardFieldSpec::standard("test-empty-virtual")).unwrap();
    let before = player.supply.clone();
    game.public.players[1].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let rival_food = game.public.players[1].supply.food;
    game.apply(play()).unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, before.food + 3);
    assert_eq!(owner.supply.grain, before.grain + 2);
    assert_eq!(owner.supply.vegetable, before.vegetable);
    assert_eq!(owner.supply.wood, 0);
    assert_eq!(game.public.players[1].supply.food, rival_food);
    assert!(!owner.played_cards.iter().any(|id| id == "A007"));
    assert_eq!(owner.card_fields[0].crop_total(CardFieldCrop::Grain), 3);
    assert_eq!(owner.card_fields[1].crop_total(CardFieldCrop::Vegetable), 2);
    game.validate().unwrap();
}

#[test]
fn a007_follows_real_clockwise_play_and_replays_at_every_seat() {
    for players in 2..=4 {
        for seat in 0..players {
            let mut game = start(players, seat);
            let original = game.state_hash();
            assert!(game.apply(play()).is_err(), "no wood for the cost");
            assert_eq!(game.state_hash(), original);
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            for (index, space) in [Space::ReedBank, Space::ClayPit, Space::DayLaborer]
                .into_iter()
                .take(players - 1)
                .enumerate()
            {
                assert_eq!(game.public.active_player, (seat + index + 1) % players);
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
            let before = game.public.players[seat].supply.clone();
            assert_eq!(game.public.active_player, seat);
            game.apply(play()).unwrap();
            let player = &game.public.players[seat];
            assert_eq!(player.supply.wood, before.wood - 1);
            assert_eq!(player.supply.food, before.food);
            assert_eq!(player.supply.grain, before.grain);
            assert!(!player.played_cards.iter().any(|id| id == "A007"));
            for (id, hand) in game.cards.hands.iter().enumerate() {
                assert_eq!(
                    hand.iter().filter(|card| card.as_str() == "A007").count(),
                    usize::from(id == (seat + 1) % players)
                );
            }
            let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
            assert_eq!(restored.state_hash(), game.state_hash());
            assert_eq!(restored.cards.hands, game.cards.hands);
        }
    }
}
