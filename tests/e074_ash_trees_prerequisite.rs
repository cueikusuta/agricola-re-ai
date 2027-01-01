//! E074's two currently sown fields are a play prerequisite. The
//! independently held fence-reserve/payment effect is not asserted here.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Space, Tile};

fn dealt(seed: u64) -> Game {
    let set = card_set_for_game(2, true);
    assert!(set.definition("E074").is_some());
    let mut hands = vec![vec!["E074".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E074");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat);
    game.apply(Action { space, detail }).unwrap();
}

fn play_ash_trees() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E074".into(),
        },
    }
}

fn planted(game: &Game) -> usize {
    game.public.players[0]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { crop: Some(_), remaining } if remaining > 0))
        .count()
}

fn reject(game: &mut Game, sown_fields: usize) {
    assert_eq!(game.public.active_player, 0);
    assert_eq!(planted(game), sown_fields);
    assert!(game.legal_spaces().contains(&Space::MeetingPlace));
    let before = game.public.clone();
    let saved = game.save_json().unwrap();
    assert!(game.apply(play_ash_trees()).is_err());
    assert_eq!(game.public, before);
    assert_eq!(game.save_json().unwrap(), saved);
}

#[test]
fn e074_actual_deal_requires_two_sown_fields_not_two_empty_field_tiles() {
    let mut game = (0..64)
        .map(dealt)
        .find(|g| g.available_spaces().contains(&Space::GrainUtilization))
        .expect("a normal reveal with the sow space from round one");
    reject(&mut game, 0);
    // Two genuine Farmland actions; obtain the two seeds from Grain Seeds.
    let cells = [1, 2];
    for (index, cell) in cells.into_iter().enumerate() {
        assert_eq!(game.public.round, index as u8 + 1);
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell });
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].farm.iter().filter(|c|
        matches!(c.tile, Tile::Field { crop: None, .. })).count(), 2);
    reject(&mut game, 0);
    let sow = |cell| Detail::Sow {
        plantings: vec![Plant { cell, crop: Crop::Grain, extra: false }],
        bake: 0,
    };
    work(&mut game, 0, Space::GrainUtilization, sow(cells[0]));
    work(&mut game, 1, Space::Forest, Detail::None);
    reject(&mut game, 1);
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 4);
    work(&mut game, 0, Space::GrainUtilization, sow(cells[1]));
    work(&mut game, 1, Space::Forest, Detail::None);
    assert_eq!(planted(&game), 2);
    game.apply(play_ash_trees()).unwrap();
    assert!(game.public.players[0].played_cards.iter().any(|id| id == "E074"));
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
}
