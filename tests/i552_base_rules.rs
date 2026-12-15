use agricola_re_ai::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::engine::{Action, BakeAllocation, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Improvement, RoundCard, Space, Tile};

fn four_player_game() -> Game {
    let mut definitions = Vec::new();
    let hands = (0..4)
        .map(|seat| {
            let mut hand = Vec::new();
            for (prefix, kind) in [
                ("occupation", CardKind::Occupation),
                ("minor", CardKind::MinorImprovement),
            ] {
                for index in 0..7 {
                    let id = format!("{prefix}_{seat}_{index}");
                    hand.push(id.clone());
                    definitions.push(CardDefinition {
                        id,
                        kind,
                        cost: vec![],
                        points: 0,
                        effects: vec![],
                        post_play: PostPlayDestination::PlayedArea,
                        use_limit: None,
                    });
                }
            }
            hand
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 552,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

fn place(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn after_meeting_place() -> Game {
    let mut game = four_player_game();
    assert_eq!(game.public.start_player, 0);
    place(&mut game, Space::DayLaborer);
    assert_eq!(game.public.active_player, 1);
    place(&mut game, Space::MeetingPlace);
    game
}

#[test]
fn meeting_place_keeps_the_current_round_clockwise() {
    let game = after_meeting_place();
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.active_player, 2);
}

#[test]
fn meeting_place_starts_the_next_round_with_the_new_token_holder() {
    let mut game = after_meeting_place();
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::GrainSeeds,
        Space::TravelingPlayers,
    ] {
        place(&mut game, space);
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 1);
}

fn occupation(space: Space, seat: usize, index: usize) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupation {
            card_id: format!("occupation_{seat}_{index}"),
        },
    }
}

fn two_occupations_for_seat_zero() -> Game {
    let mut game = four_player_game();
    game.apply(occupation(Space::Lessons, 0, 0)).unwrap();
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        place(&mut game, space);
    }
    game.apply(occupation(Space::ExtraLessons, 0, 1)).unwrap();
    for space in [Space::Fishing, Space::DayLaborer, Space::GrainSeeds] {
        place(&mut game, space);
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].played_cards.len(), 2);
    assert!(game.public.players[1].played_cards.is_empty());
    game
}

fn assert_occupation_fee(game: &Game, action: Action, fee: u32) {
    let seat = game.public.active_player;
    if fee > 0 {
        let mut short = game.clone();
        short.public.players[seat].supply.food = fee - 1;
        let before = short.state_hash();
        assert!(!short.legal_spaces().contains(&action.space));
        assert!(short.apply(action.clone()).is_err());
        assert_eq!(short.state_hash(), before);
    }
    let mut exact = game.clone();
    exact.public.players[seat].supply.food = fee;
    assert!(exact.legal_spaces().contains(&action.space));
    let Detail::PlayOccupation { card_id } = &action.detail else {
        panic!("expected an occupation");
    };
    exact.apply(action.clone()).unwrap();
    assert_eq!(exact.public.players[seat].supply.food, 0);
    assert!(exact.public.players[seat].played_cards.contains(card_id));
}

#[test]
fn basic_lessons_counts_only_the_acting_players_occupations() {
    let mut game = two_occupations_for_seat_zero();
    assert_occupation_fee(&game, occupation(Space::Lessons, 0, 2), 1);

    place(&mut game, Space::DayLaborer);
    assert_eq!(game.public.active_player, 1);
    assert_occupation_fee(&game, occupation(Space::Lessons, 1, 0), 0);
}

#[test]
fn four_player_extra_lessons_counts_only_the_acting_players_occupations() {
    let mut game = two_occupations_for_seat_zero();
    assert_occupation_fee(&game, occupation(Space::ExtraLessons, 0, 2), 2);

    place(&mut game, Space::DayLaborer);
    assert_eq!(game.public.active_player, 1);
    assert_occupation_fee(&game, occupation(Space::ExtraLessons, 1, 0), 1);
}

fn grain_utilization_game() -> Game {
    let mut game = four_player_game();
    if game.public.revealed[0] != RoundCard::GrainUtilization {
        let index = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == RoundCard::GrainUtilization)
            .unwrap();
        std::mem::swap(
            &mut game.public.revealed[0],
            &mut game.hidden_round_deck[index],
        );
    }
    let player = &mut game.public.players[0];
    player.farm[14].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    player.supply.grain = 1;
    player.improvements.push(Improvement::Fireplace2);
    game.public
        .improvement_market
        .retain(|&improvement| improvement != Improvement::Fireplace2);
    game
}

#[test]
fn grain_utilization_cannot_sow_and_bake_the_same_grain() {
    let mut game = grain_utilization_game();
    let plantings = vec![Plant {
        cell: 14,
        crop: Crop::Grain,
        extra: false,
    }];
    let baking = vec![BakeAllocation {
        improvement: Improvement::Fireplace2,
        grain: 1,
    }];
    let use_grain = |plantings, baking| Action {
        space: Space::GrainUtilization,
        detail: Detail::SowDetailed { plantings, baking },
    };

    let before = game.state_hash();
    assert!(game
        .apply(use_grain(plantings.clone(), baking.clone()))
        .is_err());
    assert_eq!(game.state_hash(), before);

    let mut enough = game.clone();
    enough.public.players[0].supply.grain = 2;
    enough
        .apply(use_grain(plantings.clone(), baking.clone()))
        .unwrap();
    assert_eq!(enough.public.players[0].supply.grain, 0);

    let mut sow_only = game.clone();
    sow_only.apply(use_grain(plantings, vec![])).unwrap();
    let sowed = &sow_only.public.players[0];
    assert_eq!(sowed.supply.grain, 0);
    assert_eq!(
        sowed.farm[14].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );

    let food_before = game.public.players[0].supply.food;
    game.apply(use_grain(vec![], baking)).unwrap();
    let baked = &game.public.players[0];
    assert_eq!(baked.supply.grain, 0);
    assert_eq!(baked.supply.food, food_before + 2);
    assert_eq!(
        baked.farm[14].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
}
