//! B002 placement conditions through the normal Meeting Place purchase.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{neighbors, Config, Game, Space};

fn game_with_mini_pasture(players: usize) -> Game {
    let config = (0..64)
        .map(|seed| Config {
            players,
            seed,
            ..Config::default()
        })
        .find(|config| {
            Game::new(config.clone())
                .available_spaces()
                .contains(&Space::Fencing)
        })
        .expect("a round-one Fencing seed");
    let set = card_set_for_game(players, true);
    let mut hands = vec![vec![]; players];
    hands[0].push("B002".to_owned());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut choices = set
            .definitions
            .iter()
            .filter(|def| def.kind == kind && def.id != "B002");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(choices.by_ref().take(count).map(|def| def.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap()
}

fn buy_mini_pasture(game: &mut Game) {
    assert_eq!(game.public.active_player, 0);
    let mut no_purchase = game.clone();
    let before_wood = game.public.players[0].supply.wood;
    no_purchase
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::None,
        })
        .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B002".to_owned(),
        },
    })
    .unwrap();
    let owner = &game.public.players[0];
    assert_eq!(
        owner.supply.food + 2,
        no_purchase.public.players[0].supply.food
    );
    assert_eq!(owner.supply.wood, before_wood);
    assert!(!owner.played_cards.iter().any(|id| id == "B002"));
    assert!(!game.cards.hands[0].iter().any(|id| id == "B002"));
    assert!(game.cards.hands[1].iter().any(|id| id == "B002"));
    game.validate().unwrap();
}

#[test]
fn b002_first_pasture_does_not_require_an_adjacent_pasture() {
    for players in 2..=4 {
        let mut game = game_with_mini_pasture(players);
        assert!(game.public.players[0].pastures.is_empty());
        assert_eq!(game.public.players[0].supply.wood, 0);
        buy_mini_pasture(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.pastures.len(), 1);
        assert_eq!(owner.pastures[0].cells.len(), 1);
        assert_eq!(owner.fences.len(), 4);
    }
}

#[test]
fn b002_existing_pasture_requires_an_adjacent_space_even_if_earlier_empty_cells_exist() {
    for players in 2..=4 {
        let mut game = game_with_mini_pasture(players);
        // Seed only the material; build the first pasture through a legal action.
        game.public.players[0].supply.wood = 4;
        let original_cell = 14;
        game.apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![original_cell]],
            },
        })
        .unwrap();
        for space in [Space::DayLaborer, Space::Forest, Space::ReedBank]
            .into_iter()
            .take(players - 1)
        {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.players[0].supply.wood, 0);
        buy_mini_pasture(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.pastures.len(), 2);
        let new_pasture = owner
            .pastures
            .iter()
            .find(|p| !p.cells.contains(&original_cell))
            .unwrap();
        assert_eq!(new_pasture.cells.len(), 1);
        assert!(neighbors(original_cell).contains(&new_pasture.cells[0]));
        assert_eq!(owner.fences.len(), 7);
    }
}
