use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Config, Game, RoundCard, Space};

fn use_space(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail }).unwrap();
}

fn fill_until(game: &mut Game, next_round: u8) {
    while game.public.round < next_round {
        let legal = game.available_spaces();
        let space = [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("one filler per remaining worker");
        use_space(game, space, Detail::None);
    }
}

fn sheep(game: &mut Game) {
    let count = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(count > 0);
    use_space(
        game,
        Space::SheepMarket,
        Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, count)),
    );
}

#[test]
fn true_work_and_replay_use_the_last_completed_harvest_not_the_newest_card() {
    let set = card_set_for_game(2, true);
    let (config, mut hands) = (0..128)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                ..Config::default()
            };
            let game = Game::with_cards(config.clone(), set.clone()).unwrap();
            let reveal: Vec<_> = game
                .public
                .revealed
                .iter()
                .chain(game.hidden_round_deck.iter().rev())
                .collect();
            (reveal[3] == &RoundCard::SheepMarket && reveal[4] == &RoundCard::WesternQuarry)
                .then_some((config, game.cards.hands))
        })
        .unwrap();
    if let Some(owner) = hands
        .iter()
        .position(|hand| hand.iter().any(|id| id == "B112"))
    {
        if owner != 0 {
            let their_slot = hands[owner].iter().position(|id| id == "B112").unwrap();
            let our_slot = hands[0]
                .iter()
                .position(|id| set.definition(id).unwrap().kind == CardKind::Occupation)
                .unwrap();
            let their_card = std::mem::replace(&mut hands[0][our_slot], "B112".into());
            hands[owner][their_slot] = their_card;
        }
    } else {
        let slot = hands[0]
            .iter()
            .position(|id| set.definition(id).unwrap().kind == CardKind::Occupation)
            .unwrap();
        hands[0][slot] = "B112".into();
    }
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    use_space(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "B112".into(),
        },
    );
    fill_until(&mut game, 4);
    assert_eq!(game.public.active_player, 0);
    let before_first = game.public.players[0].supply.grain;
    sheep(&mut game);
    assert_eq!(game.public.players[0].supply.grain, before_first);
    fill_until(&mut game, 5);
    assert_eq!(game.public.active_player, 0);

    let mut newest = game.clone();
    let grain = game.public.players[0].supply.grain;
    use_space(&mut newest, Space::WesternQuarry, Detail::None);
    assert_eq!(newest.public.players[0].supply.grain, grain);
    sheep(&mut game);
    assert_eq!(game.public.players[0].supply.grain, grain + 1);
    assert_eq!(game.public.players[1].supply.grain, 0);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn silokeeper_is_experimental_at_all_eligible_player_counts() {
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("B112")
        .is_none());
    for seats in 2..=4 {
        assert!(card_set_for_game(seats, true).definition("B112").is_some());
        assert!(card_set_for_game(seats, false).definition("B112").is_none());
    }
}
