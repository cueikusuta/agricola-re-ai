use agricola_re_ai::cards::{
    card_set_for_game, verified_b_afterworker_simple_cards, verified_band_a_cards,
    verified_band_b_cards, verified_band_d_cards, verified_band_d_three_plus_player_cards,
};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Pasture, Tile};

fn setup_game(players: usize, seed: u64, card_ids: &[&str]) -> Game {
    let mut set = card_set_for_game(players, true);
    let existing: std::collections::HashSet<String> =
        set.definitions.iter().map(|c| c.id.clone()).collect();
    set.definitions.extend(
        verified_band_a_cards()
            .into_iter()
            .chain(verified_band_b_cards())
            .chain(verified_b_afterworker_simple_cards())
            .chain(verified_band_d_cards())
            .chain(verified_band_d_three_plus_player_cards())
            .filter(|c| card_ids.contains(&c.id.as_str()) && !existing.contains(&c.id)),
    );
    let mut game = Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game setup");
    for &cid in card_ids {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|c| c != cid);
        }
        game.cards.undealt.retain(|c| c != cid);
        game.public.players[0].played_cards.push(cid.to_string());
    }
    game
}

#[test]
fn a084_silage_breeds_on_non_harvest_round_using_field_grain() {
    let mut game = setup_game(2, 58901, &["A084"]);
    game.public.round = 2; // non-harvest round
    let p = &mut game.public.players[0];
    p.supply.grain = 0;
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    p.farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![4, 5],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });

    let transition = game
        .run_post_harvest_round_end_stage()
        .expect("A084 offers its option");
    assert!(matches!(
        transition,
        agricola_re_ai::pending::Transition::Paused(_)
    ));
    game.resolve_pending_and_resume(agricola_re_ai::pending::PendingResolution::Custom {
        payload: serde_json::to_value(
            agricola_re_ai::returning_home::ReturningHomeResolution::ChooseOption { index: 0 },
        )
        .unwrap(),
    })
    .expect("A084 option resolves");
    game.dispatch_round_end().expect("round end");

    let p = &game.public.players[0];
    assert_eq!(
        p.pastures[0].quantity, 3,
        "A084 should breed 1 sheep on non-harvest round"
    );
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        },
        "A084 should allow paying grain from a sown field"
    );
}

#[test]
fn b053_sculpture_course_exchanges_stone_or_wood_on_non_harvest_round_only() {
    use agricola_re_ai::pending::{PendingResolution, Transition};
    use agricola_re_ai::returning_home::ReturningHomeResolution;

    // Stone and wood are both offered; nothing is applied before the owner
    // chooses, and choosing stone gives 4 food.
    let mut game = setup_game(2, 58902, &["B053"]);
    game.public.round = 3; // non-harvest round
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.stone = 1;
    game.public.players[0].supply.food = 0;

    let transition = game
        .run_post_harvest_round_end_stage()
        .expect("B053 offers its exchange");
    let Transition::Paused(pending) = transition else {
        panic!("B053 must pause for the optional exchange");
    };
    assert_eq!(pending.player, 0);
    assert_eq!(game.public.players[0].supply.stone, 1);
    assert_eq!(game.public.players[0].supply.food, 0);
    let options = pending.context["effect"]["op"]["options"]
        .as_array()
        .expect("B053 offers both printed exchanges");
    assert_eq!(options.len(), 2, "wood and stone are both affordable");
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::to_value(ReturningHomeResolution::ChooseOption { index: 1 }).unwrap(),
    })
    .expect("B053 stone choice resolves");
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(
        game.public.players[0].supply.food, 4,
        "choosing stone converts 1 stone into 4 food"
    );

    // Only wood is affordable: the single offered option converts 1 wood
    // into 2 food.
    let mut wooden = setup_game(2, 58902, &["B053"]);
    wooden.public.round = 5;
    wooden.public.players[0].supply.wood = 1;
    wooden.public.players[0].supply.stone = 0;
    wooden.public.players[0].supply.food = 4;
    let transition = wooden
        .run_post_harvest_round_end_stage()
        .expect("B053 wood offer");
    let Transition::Paused(pending) = transition else {
        panic!("B053 must pause for the wood exchange");
    };
    assert_eq!(
        pending.context["effect"]["op"]["options"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    wooden
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::to_value(ReturningHomeResolution::ChooseOption { index: 0 })
                .unwrap(),
        })
        .expect("B053 wood choice resolves");
    assert_eq!(wooden.public.players[0].supply.wood, 0);
    assert_eq!(wooden.public.players[0].supply.food, 6);

    // Harvest round (R4) must NOT trigger B053.
    let mut harvest = setup_game(2, 58902, &["B053"]);
    harvest.public.round = 4;
    harvest.public.players[0].supply.stone = 1;
    harvest.public.players[0].supply.food = 6;
    let transition = harvest
        .run_post_harvest_round_end_stage()
        .expect("harvest round end");
    assert!(!matches!(transition, Transition::Paused(_)));
    harvest.dispatch_round_end().expect("harvest R4");
    assert_eq!(harvest.public.players[0].supply.stone, 1);
    assert_eq!(harvest.public.players[0].supply.food, 6);
}

#[test]
fn d064_baking_course_offers_optional_bake_on_non_harvest_round_only() {
    use agricola_re_ai::pending::{PendingResolution, Transition};
    use agricola_re_ai::returning_home::ReturningHomeResolution;

    let mut game = setup_game(2, 58903, &["D064"]);
    game.public.round = 2; // non-harvest round
    let p = &mut game.public.players[0];
    p.supply.grain = 2;
    p.supply.food = 0;

    let transition = game
        .run_post_harvest_round_end_stage()
        .expect("D064 offers its optional bake");
    let Transition::Paused(pending) = transition else {
        panic!("D064 must pause for the optional bake");
    };
    assert_eq!(pending.player, 0);
    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(game.public.players[0].supply.food, 0);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::to_value(ReturningHomeResolution::ChooseOption { index: 0 }).unwrap(),
    })
    .expect("D064 bake choice resolves");
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "D064 bakes 1 grain -> 2 food without needing an oven"
    );

    // Harvest round (R4) must NOT trigger D064.
    game.public.round = 4;
    game.public.players[0].supply.grain = 1;
    let transition = game
        .run_post_harvest_round_end_stage()
        .expect("harvest round end");
    assert!(!matches!(transition, Transition::Paused(_)));
    game.dispatch_round_end().expect("harvest R4");
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.food, 2);
}

#[test]
fn d167_pure_breeder_breeds_free_on_non_harvest_round() {
    let mut game = setup_game(4, 58904, &["D167"]);
    game.public.round = 5; // non-harvest round
    let p = &mut game.public.players[0];
    p.supply.grain = 0;
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![4, 5],
        animal: Some(Animal::Boar),
        quantity: 2,
    });

    game.dispatch_round_end().expect("non-harvest R5");
    assert_eq!(
        game.public.players[0].pastures[0].quantity, 3,
        "D167 should breed 1 boar for free on non-harvest round"
    );
}

#[test]
fn d167_special_breed_counts_as_animal_acquisition_for_a153() {
    let mut game = setup_game(4, 58905, &["D167", "A153"]);
    game.public.round = 5; // non-harvest round
    let p = &mut game.public.players[0];
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![4, 5, 6],
        animal: Some(Animal::Boar),
        quantity: 4,
    });
    assert_eq!(p.animal_count(Animal::Boar), 4);

    game.dispatch_round_end().expect("non-harvest R5");

    let p = &game.public.players[0];
    assert_eq!(
        p.pastures[0].quantity, 5,
        "D167 should breed 1 boar on a non-harvest round"
    );
    assert_eq!(
        p.animal_acquisition_bonus_points, 3,
        "special-breed birth must re-evaluate A153 (5 boars -> +3 VP)"
    );
    assert!(p.animal_acquisition_bonus_fired.contains("A153"));
}
