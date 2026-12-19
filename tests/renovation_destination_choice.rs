use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, ConstructionPayment, Detail, RenovationTarget};
use agricola_re_ai::model::{
    Config, FirstRenovationStoneDiscount, Game, House, RoundCard, Space, Tile,
};
use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn renovation(space: Space, target: Option<RenovationTarget>) -> Action {
    let detail = Detail::Renovate {
        bonus_improvement: None,
        instant_bake: 0,
        pastures: Vec::new(),
    };
    Action {
        space,
        detail: target.map_or(detail.clone(), |target| Detail::WithConstructionPayment {
            detail: Box::new(detail),
            payment: ConstructionPayment::RenovationTo {
                target,
                with_wood: false,
            },
        }),
    }
}

fn c013_fixture(space: Space, revealed: RoundCard) -> Game {
    let mut game = Game::new(Config {
        seed: 42,
        players: 2,
        additional_action_space_enabled: false,
    });
    if game.public.revealed[0] != revealed {
        let current = game.public.revealed[0];
        let idx = game
            .hidden_round_deck
            .iter()
            .position(|&old| old == revealed)
            .unwrap();
        game.public.revealed[0] = revealed;
        game.hidden_round_deck[idx] = current;
    }
    assert!(game.available_spaces().contains(&space));
    let p = &mut game.public.players[game.public.active_player];
    p.farm.iter_mut().for_each(|cell| cell.tile = Tile::Empty);
    p.farm
        .iter_mut()
        .take(5)
        .for_each(|cell| cell.tile = Tile::Room);
    p.first_renovation_stone = Some(FirstRenovationStoneDiscount {
        min_wooden_rooms: 5,
        discount: 2,
        direct_to_stone: true,
    });
    p.supply.clay = 5;
    p.supply.stone = 5;
    p.supply.reed = 1;
    game
}

#[test]
fn c013_both_worker_spaces_accept_either_destination_with_its_own_cost() {
    for (space, reveal) in [
        (Space::HouseRedevelopment, RoundCard::HouseRedevelopment),
        (Space::FarmRedevelopment, RoundCard::FarmRedevelopment),
    ] {
        let pre = c013_fixture(space, reveal);
        let actor = pre.public.active_player;
        assert_eq!(
            pre.detail_hints(space).renovation_targets,
            [RenovationTarget::Clay, RenovationTarget::Stone]
        );
        let mut clay = pre.clone();
        clay.apply(renovation(space, Some(RenovationTarget::Clay)))
            .unwrap();
        let p = &clay.public.players[actor];
        assert_eq!(
            (p.house, p.supply.clay, p.supply.stone, p.supply.reed),
            (House::Clay, 0, 5, 0)
        );
        for choice in [Some(RenovationTarget::Stone), None] {
            let mut stone = pre.clone();
            stone.apply(renovation(space, choice)).unwrap();
            let p = &stone.public.players[actor];
            assert_eq!(
                (p.house, p.supply.clay, p.supply.stone, p.supply.reed),
                (House::Stone, 5, 2, 0)
            );
        }
    }
}

#[test]
fn c013_stone_discount_is_not_carried_after_the_clay_renovation() {
    let space = Space::FarmRedevelopment;
    let mut clay = c013_fixture(space, RoundCard::FarmRedevelopment);
    let actor = clay.public.active_player;
    clay.public.players[actor].house = House::Clay;
    assert_eq!(
        clay.detail_hints(space).renovation_targets,
        [RenovationTarget::Stone]
    );
    clay.apply(renovation(space, Some(RenovationTarget::Stone)))
        .unwrap();
    assert_eq!(
        clay.public.players[actor].supply.stone, 0,
        "all five rooms cost stone"
    );
}

fn real_conservator_game() -> Game {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["A087".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut defs = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A087");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = usize::from(seat != 0 || kind != CardKind::Occupation) + 6;
            hand.extend(defs.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 42,
            players: 2,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A087".into(),
        },
    })
    .unwrap();
    for _ in 0..45 {
        let spaces = game.available_spaces();
        let p = &game.public.players[0];
        let owner = game.public.active_player == 0;
        if owner
            && p.supply.clay >= 2
            && p.supply.reed >= 1
            && spaces.contains(&Space::HouseRedevelopment)
        {
            return game;
        }
        let space = if owner && p.supply.reed == 0 && spaces.contains(&Space::ReedBank) {
            Space::ReedBank
        } else if owner && p.supply.clay < 2 && spaces.contains(&Space::ClayPit) {
            Space::ClayPit
        } else {
            [
                Space::DayLaborer,
                Space::Fishing,
                Space::Forest,
                Space::GrainSeeds,
                Space::ReedBank,
            ]
            .into_iter()
            .find(|space| spaces.contains(space))
            .unwrap()
        };
        game.apply(work(space)).unwrap();
    }
    panic!("did not reach a payable renovation");
}

#[test]
fn a087_clay_only_ordinary_work_is_legal_for_human_cpu_and_replay() {
    let space = Space::HouseRedevelopment;
    let game = real_conservator_game();
    let before = game.save_json().unwrap();
    assert!(game.public.players[0].has_conservator);
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert!(game.legal_spaces().contains(&space));
    assert_eq!(
        game.detail_hints(space).renovation_targets,
        [RenovationTarget::Clay]
    );
    let mut invalid = game.clone();
    assert!(invalid
        .apply(renovation(space, Some(RenovationTarget::Stone)))
        .is_err());
    assert_eq!(invalid.save_json().unwrap(), before);

    let obs = game.observation(0).unwrap();
    let cpu = SimpleDetails.produce(&obs, space).unwrap();
    for action in [renovation(space, Some(RenovationTarget::Clay)), cpu] {
        let mut branch = game.clone();
        branch.apply(action).unwrap();
        assert_eq!(branch.public.players[0].house, House::Clay);
        let saved = branch.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

#[test]
fn c013_explicit_targets_preserve_the_target_specific_card_costs_and_prohibition() {
    let space = Space::HouseRedevelopment;
    let mut base = c013_fixture(space, RoundCard::HouseRedevelopment);
    let actor = base.public.active_player;
    let p = &mut base.public.players[actor];
    // D121 specifies exactly one clay and one reed. Keep that fixed
    // price rather than applying the normal D081 formula to this route.
    p.played_cards.push("D121".into());
    p.supply.clay = 1;
    p.supply.reed = 1;
    let mut clay = base.clone();
    clay.apply(renovation(space, Some(RenovationTarget::Clay)))
        .unwrap();
    assert_eq!(clay.public.players[actor].supply.clay, 0);
    assert_eq!(clay.public.players[actor].supply.reed, 0);

    let mut stone = base.clone();
    // The ordinary stone route applies D081 to reed and stacks D154's
    // separate two-stone discount with C013's.
    let p = &mut stone.public.players[actor];
    p.renovation_reed_discount = 1;
    p.played_cards.push("D154".into());
    p.supply.stone = 1;
    p.supply.reed = 0;
    stone
        .apply(renovation(space, Some(RenovationTarget::Stone)))
        .unwrap();
    assert_eq!(stone.public.players[actor].supply.stone, 0);

    base.public.players[actor].renovation_forbidden = true;
    assert!(!base.legal_spaces().contains(&space));
    let before = serde_json::to_vec(&base).unwrap();
    assert!(base
        .apply(renovation(space, Some(RenovationTarget::Clay)))
        .is_err());
    assert_eq!(serde_json::to_vec(&base).unwrap(), before);
}

#[test]
fn a087_human_session_lists_and_executes_a_clay_only_choice() {
    use agricola_re_ai::web::Session;
    use serde_json::{json, Value};
    let game = real_conservator_game();
    let mut session = Session::new(Config::default()).unwrap();
    let mut carrier = session.export_save().unwrap();
    carrier["game"] = serde_json::from_str::<Value>(&game.save_json().unwrap()).unwrap();
    session.import_save(&carrier).unwrap();

    let data = session.view();
    let hints = &data["detail_hints"]["house_redevelopment"];
    assert_eq!(hints["renovation_targets"], json!(["clay"]));
    assert_eq!(hints["renovation_payments"][0]["target"], "clay");
    assert_eq!(hints["renovation_payments"][0]["ordinary"]["amount"], 2);
    session
        .play(
            &serde_json::to_value(renovation(
                Space::HouseRedevelopment,
                Some(RenovationTarget::Clay),
            ))
            .unwrap(),
        )
        .unwrap();
    let saved = session.export_save().unwrap();
    let after = Game::load_json(&serde_json::to_string(&saved["game"]).unwrap()).unwrap();
    assert_eq!(after.public.players[0].house, House::Clay);
}

#[test]
fn selecting_clay_keeps_a123_material_substitution() {
    let space = Space::HouseRedevelopment;
    let mut game = c013_fixture(space, RoundCard::HouseRedevelopment);
    let actor = game.public.active_player;
    let p = &mut game.public.players[actor];
    p.frame_builder_substitution = true;
    p.supply.clay = 3;
    p.supply.wood = 1;
    assert!(game
        .detail_hints(space)
        .renovation_targets
        .contains(&RenovationTarget::Clay));
    game.apply(renovation(space, Some(RenovationTarget::Clay)))
        .unwrap();
    let p = &game.public.players[actor];
    assert_eq!((p.house, p.supply.clay, p.supply.wood), (House::Clay, 0, 0));
}

#[test]
fn a087_can_spend_either_material_on_either_standard_space() {
    for (space, reveal) in [
        (Space::HouseRedevelopment, RoundCard::HouseRedevelopment),
        (Space::FarmRedevelopment, RoundCard::FarmRedevelopment),
    ] {
        let mut base = c013_fixture(space, reveal);
        let actor = base.public.active_player;
        let p = &mut base.public.players[actor];
        p.has_conservator = true;
        p.first_renovation_stone = None;
        assert_eq!(
            base.detail_hints(space).renovation_targets,
            [RenovationTarget::Clay, RenovationTarget::Stone]
        );
        let mut clay = base.clone();
        clay.apply(renovation(space, Some(RenovationTarget::Clay)))
            .unwrap();
        let p = &clay.public.players[actor];
        assert_eq!(
            (p.house, p.supply.clay, p.supply.stone),
            (House::Clay, 0, 5)
        );

        base.apply(renovation(space, Some(RenovationTarget::Stone)))
            .unwrap();
        let p = &base.public.players[actor];
        assert_eq!(
            (p.house, p.supply.clay, p.supply.stone),
            (House::Stone, 5, 0)
        );
    }
}
