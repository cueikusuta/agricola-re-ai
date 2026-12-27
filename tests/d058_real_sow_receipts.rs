//! Genuine D058 play, actual vegetable sow receipts and canonical saved replay.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Space, Tile};

#[test]
fn d058_real_r5_play_and_later_vegetable_sow_action_receipts() {
    let set=card_set_for_game(2,true);
    assert!(set.definition("D058").is_some());
    let mut hands=vec![vec!["D058".to_owned()],Vec::new()];
    for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
        let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&card.id!="D058");
        for hand in &mut hands {
            let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
            hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
        }
    }
    let mut game=Game::with_cards_and_hands_with_start_player(
        Config {players:2,seed:3725,additional_action_space_enabled:false},set,hands,0,
    ).unwrap();
    let work=|g:&mut Game,space,detail|g.apply(Action {space,detail}).unwrap();
    let mut fields=Vec::new();
    for round in 1..=3 {
        assert_eq!(game.public.round,round);
        let cell=game.detail_hints(Space::Farmland).plow_cells[0];
        fields.push(cell);
        work(&mut game,Space::Farmland,Detail::Plow {cell});
        work(&mut game,Space::ClayPit,Detail::None);
        work(&mut game,if round==1 {Space::Forest} else {Space::DayLaborer},Detail::None);
        work(&mut game,Space::Fishing,Detail::None);
    }
    assert_eq!(game.public.round,4);
    for space in [Space::DayLaborer,Space::Forest,Space::Fishing,Space::ClayPit] {
        work(&mut game,space,Detail::None);
    }
    assert_eq!(game.public.round,5);
    let wood=game.public.players[0].supply.wood;
    assert!(wood>=1);
    work(&mut game,Space::MeetingPlace,Detail::PlayMinor {card_id:"D058".into()});
    assert!(game.public.players[0].played_cards.iter().any(|id|id=="D058"));
    assert_eq!(game.public.players[0].supply.wood,wood-1);
    for space in [Space::Forest,Space::DayLaborer,Space::ClayPit] {
        work(&mut game,space,Detail::None);
    }
    while !game.available_spaces().contains(&Space::VegetableSeeds) {
        assert!(game.public.round<=9);
        for space in [Space::DayLaborer,Space::Forest,Space::Fishing,Space::ClayPit] {
            work(&mut game,space,Detail::None);
        }
    }
    for (index,cell) in fields[..2].iter().copied().enumerate() {
        assert_eq!(game.public.active_player,0);
        work(&mut game,Space::VegetableSeeds,Detail::None);
        work(&mut game,Space::Forest,Detail::None);
        let before=game.public.players[0].supply.food;
        work(&mut game,Space::GrainUtilization,Detail::Sow {
            plantings:vec![Plant {cell,crop:Crop::Vegetable,extra:false}],bake:0,
        });
        let owner=&game.public.players[0];
        assert_eq!(owner.supply.food,before+(index as u32+1));
        assert_eq!(owner.vegetable_field_count(),index+1);
        assert!(matches!(owner.farm[cell].tile,Tile::Field {crop:Some(Crop::Vegetable),remaining:2}));
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
        work(&mut game,Space::ClayPit,Detail::None);
    }
    // A grain-only sow while the real vegetable fields stand pays nothing.
    assert!(game.public.players[0].vegetable_field_count()>0);
    work(&mut game,Space::GrainSeeds,Detail::None);
    work(&mut game,Space::Forest,Detail::None);
    let before=game.public.players[0].supply.food;
    work(&mut game,Space::GrainUtilization,Detail::Sow {
        plantings:vec![Plant {cell:fields[2],crop:Crop::Grain,extra:false}],bake:0,
    });
    assert_eq!(game.public.players[0].supply.food,before);
    assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
}

#[test]
fn d058_real_virtual_and_physical_vegetable_fields_share_one_receipt() {
    use agricola_re_ai::card_field::CardFieldCrop;
    use agricola_re_ai::engine::card_field_sow_cell;
    let set = card_set_for_game(2, true);
    let featured = ["D058", "C070", "A114", "B101", "A117"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !featured.contains(&card.id.as_str())
        });
        for hand in &mut hands {
            let have = hand.iter().filter(|id|
                set.definition(id).is_some_and(|card| card.kind == kind)).count();
            hand.extend(pool.by_ref().take(7-have).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {players:2, seed:3725, additional_action_space_enabled:false},set,hands,0
    ).unwrap();
    let work = |g: &mut Game, space, detail| g.apply(Action {space,detail}).unwrap();
    for (round,id,second) in [(1,"A114",Space::Forest),(2,"B101",Space::Fishing),(3,"A117",Space::Fishing)] {
        assert_eq!(game.public.round,round);
        work(&mut game,Space::Lessons,Detail::PlayOccupation {card_id:id.into()});
        work(&mut game,Space::ClayPit,Detail::None);
        work(&mut game,second,Detail::None);
        work(&mut game,Space::ReedBank,Detail::None);
    }
    assert_eq!(game.public.round,4);
    work(&mut game,Space::MeetingPlace,Detail::PlayMinor {card_id:"C070".into()});
    work(&mut game,Space::ClayPit,Detail::None);
    work(&mut game,Space::DayLaborer,Detail::None);
    work(&mut game,Space::Forest,Detail::None);
    assert_eq!(game.public.round,5);
    work(&mut game,Space::MeetingPlace,Detail::PlayMinor {card_id:"D058".into()});
    work(&mut game,Space::ClayPit,Detail::None);
    let physical=game.detail_hints(Space::Farmland).plow_cells[0];
    work(&mut game,Space::Farmland,Detail::Plow {cell:physical});
    work(&mut game,Space::Forest,Detail::None);
    let virtual_index=game.public.players[0].card_fields.iter().position(|field|
        field.spec.card_id=="C070").expect("actual played lettuce field");
    let virtual_cell=card_field_sow_cell(virtual_index,0);
    while !game.available_spaces().contains(&Space::VegetableSeeds) {
        assert!(game.public.round<=9);
        for space in [Space::Fishing,Space::Forest,Space::GrainSeeds,Space::ClayPit] {
            work(&mut game,space,Detail::None);
        }
    }
    for (count,cell) in [(1,virtual_cell),(2,physical)] {
        work(&mut game,Space::VegetableSeeds,Detail::None);
        work(&mut game,Space::Forest,Detail::None);
        let before=game.public.players[0].supply.food;
        work(&mut game,Space::GrainUtilization,Detail::Sow {
            plantings:vec![Plant {cell,crop:Crop::Vegetable,extra:false}],bake:0,
        });
        let owner=&game.public.players[0];
        assert_eq!(owner.supply.food,before+count);
        assert_eq!(owner.vegetable_field_count(),count as usize);
        assert!(owner.card_fields[virtual_index].crop_total(CardFieldCrop::Vegetable)>0);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
        work(&mut game,Space::ClayPit,Detail::None);
    }
}
