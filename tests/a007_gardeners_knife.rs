//! A007 on-play field counts, cost, and pass-left through the game engine.
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, Good, Player, Space, Tile};
use agricola_re_ai::registry::{build_default_registry, CardPool};

fn definition() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A007")
        .unwrap()
}

// Isolated filler cards avoid unrelated card effects and make 2-4 player
// games dealable without relying on a particular built-in pool size.
fn card_set(players: usize) -> CardSet {
    let mut definitions = vec![definition()];
    for i in 0..7 * players {
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("filler_{kind:?}_{i}"),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    CardSet { definitions }
}

fn fixture(players: usize, seat: usize) -> Game {
    let config = Config {
        players,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, card_set(players)).unwrap();
    game.start_round().unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A007");
    }
    game.cards.undealt.retain(|id| id != "A007");
    game.cards.hands[seat].push("A007".to_owned());
    game.public.active_player = seat;
    game.public.players[seat].supply.wood = 1;
    game
}

fn action() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A007".to_owned(),
        },
    }
}

fn field(game: &mut Game, seat: usize, cell: usize, crop: Option<Crop>, remaining: u8) {
    game.public.players[seat].farm[cell].tile = Tile::Field { crop, remaining };
}

#[test]
fn a007_definition_and_pool_eligibility() {
    let card = definition();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert!(!card
        .effects
        .iter()
        .any(|e| matches!(e, CardEffect::Prerequisite { .. })));
    assert!(card
        .effects
        .iter()
        .any(|e| matches!(e, CardEffect::PostPlayPassLeft)));
    let registry = build_default_registry().unwrap();
    let registered = registry.get_by_external("A007").unwrap();
    assert_eq!(registered.to_card_definition(), card);
    for players in 2..=4 {
        assert!(CardPool::new(&registry, players, true).contains(registered.id));
        assert!(card_set_for_game(players, true)
            .definition("A007")
            .is_some());
    }
}

#[test]
fn a007_normal_counts_fields_not_crops_or_other_players() {
    let mut game = fixture(2, 0);
    field(&mut game, 0, 1, Some(Crop::Grain), 3);
    field(&mut game, 0, 2, Some(Crop::Grain), 1);
    field(&mut game, 0, 3, Some(Crop::Vegetable), 2);
    field(&mut game, 0, 4, None, 0);
    field(&mut game, 1, 1, Some(Crop::Grain), 2);
    game.public.players[0].supply.grain = 5;
    let before = game.public.players[0].supply.clone();
    let other = game.public.players[1].supply.clone();
    let meeting_food = *game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .unwrap_or(&0);
    game.apply(action()).unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, before.food + 2 + meeting_food);
    assert_eq!(owner.supply.grain, before.grain + 1);
    assert_eq!(owner.supply.wood, 0);
    assert_eq!(game.public.players[1].supply, other);
    assert!(!owner.played_cards.iter().any(|id| id == "A007"));
    assert!(!game.cards.hands[0].iter().any(|id| id == "A007"));
    assert!(game.cards.hands[1].iter().any(|id| id == "A007"));
    assert!(!game.has_pending());
    game.validate().unwrap();
}

#[test]
fn a007_zero_fields_still_costs_and_passes() {
    let mut game = fixture(2, 0);
    field(&mut game, 0, 1, None, 0);
    game.public.players[0].supply.grain = 8;
    game.public.players[0].supply.vegetable = 4;
    let before = game.public.players[0].supply.clone();
    let meeting_food = *game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .unwrap_or(&0);
    game.apply(action()).unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, before.food + meeting_food);
    assert_eq!(owner.supply.grain, before.grain);
    assert_eq!(owner.supply.wood, 0);
    assert!(game.cards.hands[1].iter().any(|id| id == "A007"));
}

#[test]
fn a007_missing_cost_rejects_without_state_change() {
    let mut game = fixture(2, 0);
    field(&mut game, 0, 1, Some(Crop::Grain), 1);
    game.public.players[0].supply.wood = 0;
    let before = game.state_hash();
    assert!(game.validate_action(&action()).is_err());
    assert!(game.apply(action()).is_err());
    assert_eq!(game.state_hash(), before);
    assert!(game.cards.hands[0].iter().any(|id| id == "A007"));
}

#[test]
fn a007_passes_left_in_two_three_and_four_player_games() {
    for players in 2..=4 {
        for seat in 0..players {
            let mut game = fixture(players, seat);
            game.apply(action()).unwrap();
            let left = (seat + players - 1) % players;
            for (index, hand) in game.cards.hands.iter().enumerate() {
                assert_eq!(hand.iter().any(|id| id == "A007"), index == left);
            }
            game.validate().unwrap();
        }
    }
}

#[test]
fn a007_legacy_on_play_helper_uses_the_same_field_counts() {
    let set = card_set(2);
    let mut hand = vec!["A007".to_owned()];
    let mut player = Player::new(0, 0);
    player.supply.wood = 1;
    player.farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    player.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    agricola_re_ai::cards::play(
        &set,
        &mut hand,
        &mut player,
        "A007",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .unwrap();
    assert_eq!(player.supply.food, 1);
    assert_eq!(player.supply.grain, 1);
    assert_eq!(player.supply.wood, 0);
}
