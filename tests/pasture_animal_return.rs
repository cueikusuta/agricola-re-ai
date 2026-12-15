//! Animal returns preserve the fenced farm, including through real D009 play.
use agricola_re_ai::cards::{verified_basic_card_set, verified_exchange_cards, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Pasture, Space};

fn fenced_sheep() -> (Game, usize) {
    let config = Config {
        players: 2,
        seed: 2,
        additional_action_space_enabled: false,
    };
    let mut cards = verified_basic_card_set(2).unwrap();
    cards.definitions.push(
        verified_exchange_cards()
            .into_iter()
            .find(|card| card.id == "D009")
            .unwrap(),
    );
    let dealt = Game::with_cards(config.clone(), cards.clone()).unwrap();
    let owner = dealt.public.active_player;
    let mut hands = dealt.cards.hands;
    // Keep a legal 7+7 deal while arranging ownership of the test's real card.
    if !hands[owner].iter().any(|id| id == "D009") {
        let slot = hands[owner]
            .iter()
            .position(|id| cards.definition(id).unwrap().kind == CardKind::MinorImprovement)
            .unwrap();
        let displaced = std::mem::replace(&mut hands[owner][slot], "D009".into());
        let other = (owner + 1) % 2;
        if let Some(slot) = hands[other].iter().position(|id| id == "D009") {
            hands[other][slot] = displaced;
        }
    }
    let mut game =
        Game::with_cards_and_hands_with_start_player(config, cards, hands, owner).unwrap();

    // Collect real wood, build two adjacent one-cell pastures in round 3,
    // then take both sheep from the round-4 accumulation into the first one.
    for _ in 0..2 {
        for space in [
            Space::Forest,
            Space::DayLaborer,
            Space::ReedBank,
            Space::GrainSeeds,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    for space in [Space::Forest, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2], vec![3]],
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, owner);
    let pasture = game.public.players[owner].pastures[0].id;
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            to_pastures: vec![(pasture, 2)],
            ..AnimalPlan::discard_all(Animal::Sheep, 0)
        }),
    })
    .unwrap();
    game.validate().unwrap();
    (game, owner)
}

fn layout(pastures: &[Pasture]) -> Vec<(u8, Vec<usize>)> {
    pastures.iter().map(|p| (p.id, p.cells.clone())).collect()
}

#[test]
fn pasture_return_is_atomic_on_shortage_and_keeps_empty_pastures_and_fences() {
    let (mut game, owner) = fenced_sheep();
    let initial = game.save_json().unwrap();
    assert_eq!(game.public.players[owner].pastures.len(), 2);

    assert!(game.public.players[owner]
        .remove_animals(Animal::Sheep, 3)
        .is_err());
    assert!(
        game.save_json().unwrap() == initial,
        "insufficient return must change nothing"
    );
    game.public.players[owner]
        .remove_animals(Animal::Sheep, 0)
        .unwrap();
    assert!(
        game.save_json().unwrap() == initial,
        "zero return is a no-op"
    );

    let player = &mut game.public.players[owner];
    let original_layout = layout(&player.pastures);
    let original_fences = player.fences.clone();
    let original_cells = player.farm.clone();
    player.remove_animals(Animal::Sheep, 1).unwrap();
    assert_eq!(
        (player.pastures[0].animal, player.pastures[0].quantity),
        (Some(Animal::Sheep), 1)
    );
    assert_eq!(layout(&player.pastures), original_layout);

    player.remove_animals(Animal::Sheep, 1).unwrap();
    assert!(player
        .pastures
        .iter()
        .all(|p| p.animal.is_none() && p.quantity == 0));
    assert_eq!(layout(&player.pastures), original_layout);
    assert_eq!(player.fences, original_fences);
    assert_eq!(player.farm, original_cells);
    game.validate().unwrap();
}

#[test]
fn d009_returns_both_sheep_without_losing_fences_and_replays() {
    let (mut game, owner) = fenced_sheep();
    let original_layout = layout(&game.public.players[owner].pastures);
    let original_fences = game.public.players[owner].fences.clone();

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.active_player, owner);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D009".into(),
        },
    })
    .unwrap();

    let player = &game.public.players[owner];
    assert_eq!(layout(&player.pastures), original_layout);
    assert_eq!(player.fences, original_fences);
    assert_eq!(player.animal_count(Animal::Sheep), 0);
    assert_eq!(player.animal_count(Animal::Boar), 1);
    assert_eq!(player.animal_count(Animal::Cattle), 1);
    assert!(game.cards.hands[(owner + 1) % 2]
        .iter()
        .any(|id| id == "D009"));
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.log.events, game.log.events);
}
