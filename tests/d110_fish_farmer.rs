use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{card_set_for_game, CardKind, CardState};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Player, Space};
use agricola_re_ai::{Config, Game};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn fish_farmer_uses_the_pre_placement_fishing_tier_only() {
    let set = card_set_for_game(2, true);
    for old in [None, Some(0), Some(1), Some(2), Some(3), Some(8)] {
        for current in 0..5 {
            for action in [
                Space::ReedBank,
                Space::ClayPit,
                Space::Forest,
                Space::Fishing,
                Space::Hollow,
            ] {
                let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
                players[0].played_cards.push("D110".into());
                let mut standing = BTreeMap::from([(Space::Fishing, current)]);
                let pre = old.map(|count| BTreeMap::from([(Space::Fishing, count)]));
                let mut budget = 64;
                let mut uses = BTreeMap::new();
                dispatch_after_worker_with_previous(
                    &set,
                    0,
                    action,
                    None,
                    &mut CardState::default(),
                    &mut players,
                    &mut vec![],
                    &mut BTreeMap::new(),
                    1,
                    0,
                    &BTreeSet::new(),
                    &mut standing,
                    &BTreeMap::new(),
                    &mut budget,
                    &mut uses,
                    &mut BTreeMap::new(),
                    &BTreeMap::new(),
                    &mut None,
                    false,
                    &mut BTreeMap::new(),
                    None,
                    pre.as_ref(),
                    None,
                    1,
                    vec![],
                )
                .unwrap();
                let entitled = match old {
                    Some(1) => action == Space::ReedBank,
                    Some(2) => action == Space::ClayPit,
                    Some(3..) => action == Space::Forest,
                    _ => false,
                };
                assert_eq!(
                    players[0].supply.food,
                    u32::from(entitled) * 2,
                    "{old:?} -> {current} on {action:?}"
                );
                assert_eq!(players[1].supply.food, 0);
                assert_eq!(64 - budget, u32::from(entitled));
                assert_eq!(
                    uses.get("D110:WorkerPlaced").copied().unwrap_or(0),
                    u32::from(entitled)
                );

                assert_eq!(standing[&Space::Fishing], current);
            }
        }
    }
}

#[test]
fn fish_farmer_grants_two_food_from_a_real_worker_and_replays() {
    let set = card_set_for_game(2, true);
    let occupations: Vec<_> = std::iter::once("D110".to_owned())
        .chain(
            set.definitions
                .iter()
                .filter(|d| d.kind == CardKind::Occupation && d.id != "D110")
                .map(|d| d.id.clone())
                .take(13),
        )
        .collect();
    let minors: Vec<_> = set
        .definitions
        .iter()
        .filter(|d| d.kind == CardKind::MinorImprovement)
        .map(|d| d.id.clone())
        .take(14)
        .collect();
    let hands: Vec<Vec<_>> = (0..2)
        .map(|seat| {
            (seat * 7..seat * 7 + 7)
                .flat_map(|i| [occupations[i].clone(), minors[i].clone()])
                .collect()
        })
        .collect();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 5,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D110".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.accumulations[&Space::Fishing], 1);
    let before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, before + 2);
    assert_eq!(game.public.accumulations[&Space::Fishing], 1);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.accumulations[&Space::Fishing], 2);
    let food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food + 2);
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(
        game.public.players[0].supply.food,
        food + 2,
        "Forest cannot use Fishing's 2-food tier"
    );
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.accumulations[&Space::Fishing], 3);
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food + 4);
    assert_eq!(game.public.accumulations[&Space::Fishing], 3);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}
