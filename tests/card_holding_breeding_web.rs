use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Config, Game, Space};
use agricola_re_ai::web::Session;
use serde_json::json;

#[test]
fn card_boar_and_house_boar_are_a_real_breeding_pair_without_b165() {
    let deck = card_set_for_game(4, true);
    let mut hands = vec![vec!["A011".into(), "E165".into()], vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = deck
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !["A011", "E165", "B165"].contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(7 - usize::from(seat == 0))
                    .map(|c| c.id.clone()),
            );
        }
    }
    let mut board = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 22,
            ..Config::default()
        },
        deck,
        hands,
        1,
    )
    .unwrap();
    let last = loop {
        let active = board.public.active_player;
        let first = board.public.workers_placed[active] == 0;
        if (board.public.round, active, first) == (2, 0, true) {
            board
                .apply_free(
                    0,
                    agricola_re_ai::engine::FreeAction::RearrangeAnimals {
                        pasture: vec![],
                        stables: vec![],
                        pet: None,
                        stable_extras: vec![],
                        cards: vec![agricola_re_ai::engine::CardAnimalState {
                            card_id: "A011".into(),
                            animals: vec![Animal::Boar],
                        }],
                    },
                )
                .unwrap();
        }
        let planned = match (board.public.round, active, first) {
            (1, 0, true) => Some((Space::Farmland, Detail::Plow { cell: 2 })),
            (1, 0, false) => Some((
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A011".into(),
                },
            )),
            (2, 0, true) => Some((
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E165".into(),
                },
            )),
            (3, 1, true) => Some((Space::MeetingPlace, Detail::None)),
            _ => None,
        };
        let (space, detail) = planned.unwrap_or_else(|| {
            (
                [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::Forest,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::Grove,
                    Space::Copse,
                    Space::TravelingPlayers,
                    Space::Hollow,
                ]
                .into_iter()
                .find(|s| board.legal_spaces().contains(s))
                .unwrap(),
                Detail::None,
            )
        });
        let action = Action { space, detail };
        if board.public.round == 4 && board.public.workers_placed.iter().sum::<u8>() == 7 {
            break action;
        }
        board.apply(action).unwrap();
    };
    assert_eq!(board.public.active_player, 0);
    let player = &board.public.players[0];
    assert_eq!(player.pet, Some(Animal::Boar));
    assert_eq!(
        player
            .card_animal_holdings
            .iter()
            .find(|c| c.card_id == "A011")
            .unwrap()
            .animals,
        [Animal::Boar]
    );
    assert_eq!(player.animal_count(Animal::Boar), 2);
    let mut web = Session::new(board.config.clone()).unwrap();
    let mut save = web.export_save().unwrap();
    save["game"] = serde_json::from_str(&board.save_json().unwrap()).unwrap();
    web.import_save(&save).unwrap();
    if std::env::var_os("EXPORT_A011_BROWSER_FIXTURE").is_some() {
        println!(
            "A011_BROWSER_FIXTURE={}",
            json!({"space":last.space,"save_text":save.to_string()})
        );
    }
    web.play(&json!(last)).unwrap();
    web.harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let view = web.view();
    assert_eq!(view["harvest"]["phase"], "breeding");
    assert!(view["breeding_hints"]["eligible"]
        .as_array()
        .unwrap()
        .iter()
        .any(|h| h["species"] == "boar"));
    let error = web
        .harvest(&json!({"breeding":{"births":[],"before_birth":null}}))
        .unwrap_err();
    assert_eq!(
        error,
        "one birth decision required for each breeding species"
    );
    web.harvest(&json!({"breeding":{"births":[{"species":"boar","destination":"Discard"}],"before_birth":null}})).unwrap();
    let saved = web.export_save().unwrap();
    let replay = Game::load_json(&saved["game"].to_string()).unwrap();
    assert_eq!(replay.public.round, 5);
    assert_eq!(replay.public.players[0].animal_count(Animal::Boar), 2);
}

#[test]
fn breeding_hints_use_the_existing_one_sheep_threshold() {
    use agricola_re_ai::hints::breeding_hints;
    use agricola_re_ai::model::Player;
    let mut player = Player::new(0, 0);
    player.pet = Some(Animal::Sheep);
    assert!(breeding_hints(&player).eligible.is_empty());
    player.sheep_breeding_requirement = Some(1);
    let hints = breeding_hints(&player);
    assert_eq!(hints.eligible.len(), 1);
    assert_eq!(hints.eligible[0].species, Animal::Sheep);
}
