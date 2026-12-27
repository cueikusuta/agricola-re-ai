//! B078 normal deal, late absolute round scheduling and canonical restamp rejection.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundSpacePayload, Space};

#[test]
fn b078_actual_round_five_play_rejects_restamped_future_delivery_changes() {
    let set=card_set_for_game(2,true);
    assert!(set.definition("B078").is_some());
    let mut hands=vec![vec!["B078".to_owned()],Vec::new()];
    for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
        let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&card.id!="B078");
        for hand in &mut hands {
            let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
            hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
        }
    }
    let mut game=Game::with_cards_and_hands_with_start_player(
        Config {players:2,seed:3664,additional_action_space_enabled:false},set,hands,0
    ).unwrap();
    for round in 1..=4 {
        assert_eq!(game.public.round,round);
        for space in [Space::Forest,Space::ClayPit,Space::DayLaborer,Space::ReedBank] {
            game.apply(Action {space,detail:Detail::None}).unwrap();
        }
    }
    assert_eq!(game.public.round,5);
    let before=game.public.players[0].supply.food;
    assert!(before>=2);
    game.apply(Action {space:Space::MeetingPlace,
        detail:Detail::PlayMinor {card_id:"B078".into()}}).unwrap();
    let owner=&game.public.players[0];
    assert_eq!(owner.supply.food,before-2);
    assert_eq!(owner.supply.reed,0);
    assert_eq!(owner.round_space_deliveries.keys().copied().collect::<Vec<_>>(),vec![8,10,12]);
    let entry=owner.round_space_deliveries[&8][0].clone();
    assert_eq!(entry.card_id,"B078");
    assert_eq!(entry.payload,RoundSpacePayload::Good {good:Good::Reed,amount:1});
    assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    for variant in 0..5 {
        let mut forged=game.clone();
        let change=forged.public.players[0].round_space_deliveries.remove(&8).unwrap();
        match variant {
            0=>{}, // missing delivery
            1=>{forged.public.players[0].round_space_deliveries.insert(9,change);},
            2=>{forged.public.players[1].round_space_deliveries.insert(8,change);},
            3=>{
                let mut doubled=change;
                doubled.push(entry.clone());
                forged.public.players[0].round_space_deliveries.insert(8,doubled);
            },
            _=>{
                let mut modified=change;
                modified[0].payload=RoundSpacePayload::Good {good:Good::Reed,amount:2};
                forged.public.players[0].round_space_deliveries.insert(8,modified);
            },
        }
        // save_json stamps the modified snapshot; only normal recorded-play
        // replay can reconstruct which future deliveries were actually earned.
        let stamped=forged.save_json().unwrap();
        let result=Game::load_json(&stamped);
        assert!(matches!(result,Err(ref error) if error.contains("saved material deliveries differ")),
            "variant {variant}: forged schedule must fail canonical replay");
    }
    for space in [Space::ClayPit,Space::DayLaborer,Space::ReedBank] {
        game.apply(Action {space,detail:Detail::None}).unwrap();
    }
    while game.public.round<8 {
        for space in [Space::Forest,Space::ClayPit,Space::DayLaborer,Space::ReedBank] {
            game.apply(Action {space,detail:Detail::None}).unwrap();
        }
    }
    assert_eq!(game.public.round,8);
    assert_eq!(game.public.players[0].supply.reed,1);
    assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
}
