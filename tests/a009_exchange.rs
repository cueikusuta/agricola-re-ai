use agricola_re_ai::cards::{can_play, card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Space};

fn start(quantity: u32) -> Game {
    let players = 2;
    let seat = 0;
    let cards = card_set_for_game(players, true);
    let mut hands = vec![vec![]; players];
    hands[seat].push("A009".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut source = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A009");
        for (player, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(player == seat && kind == CardKind::MinorImprovement);
            hand.extend(source.by_ref().take(7 - reserved).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 7,
            additional_action_space_enabled: false,
        },
        cards,
        hands,
        seat,
    )
    .unwrap();
    let take = |g: &mut Game, target, detail| {
        for _ in 0..48 {
            let legal = g.legal_spaces();
            if g.public.active_player == 0 && legal.contains(&target) {
                g.apply(Action {
                    space: target,
                    detail,
                })
                .unwrap();
                return;
            }
            let space = [
                Space::Fishing,
                Space::DayLaborer,
                Space::ReedBank,
                Space::GrainSeeds,
                Space::ClayPit,
            ]
            .into_iter()
            .find(|s| legal.contains(s))
            .unwrap();
            g.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        panic!("could not reach {target:?}");
    };
    take(&mut game, Space::Forest, Detail::None);
    take(&mut game, Space::ClayPit, Detail::None);
    take(&mut game, Space::Forest, Detail::None);
    take(
        &mut game,
        Space::Fencing,
        Detail::Fence {
            pastures: vec![vec![14]],
        },
    );
    take(
        &mut game,
        Space::PigMarket,
        Detail::Animals(AnimalPlan {
            animal: Animal::Boar,
            pet: true,
            discard: 0,
            cook: 0,
            to_cards: vec![],
            to_pastures: vec![],
            to_stables: vec![],
        }),
    );
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    take(
        &mut game,
        Space::SheepMarket,
        Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            pet: false,
            discard: sheep - quantity,
            cook: 0,
            to_cards: vec![],
            to_pastures: vec![(0, quantity)],
            to_stables: vec![],
        }),
    );
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.active_player, 0);
    let player = &game.public.players[0];
    let set = card_set_for_game(2, true);
    let card = set.definition("A009").unwrap();
    let offered = can_play(&set, card, player, game.public.round, 0);
    assert_eq!(offered, quantity == 1);
    assert_eq!(player.animal_count(Animal::Sheep), quantity);
    game.validate().unwrap();
    game
}

fn play() -> Action {
    Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A009".into(),
        },
    }
}

#[test]
fn occupied_pasture_rejects_exchange_without_mutation() {
    let mut game = start(2);
    let before = game.save_json().unwrap();
    assert!(game.validate_action(&play()).is_err());
    assert!(game.apply(play()).is_err());
    assert_eq!(game.save_json().unwrap(), before);
}

#[test]
fn last_sheep_frees_the_cattle_pasture_and_passes_left_on_replay() {
    let mut game = start(1);
    let mut replay = Game::load_json(&game.save_json().unwrap()).unwrap();
    for g in [&mut game, &mut replay] {
        g.validate_action(&play()).unwrap();
        g.apply(play()).unwrap();
        g.validate().unwrap();
        let owner = &g.public.players[0];
        assert_eq!(owner.pet, Some(Animal::Boar));
        assert_eq!(owner.animal_count(Animal::Sheep), 0);
        assert_eq!(owner.pastures[0].animal, Some(Animal::Cattle));
        assert_eq!(owner.pastures[0].quantity, 1);
        assert!(!owner.played_cards.iter().any(|id| id == "A009"));
        assert!(!g.cards.hands[0].iter().any(|id| id == "A009"));
        assert_eq!(g.cards.hands[1].iter().filter(|id| *id == "A009").count(), 1);
    }
    assert_eq!(game.state_hash(), replay.state_hash());
}
