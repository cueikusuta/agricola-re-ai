use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn setup() -> Game {
    let mut set = card_set_for_game(2, true);
    assert!(set.definition("A035").is_none());
    set.definitions.push(CardDefinition {
        id: "A035".into(),
        kind: CardKind::MinorImprovement,
        use_limit: None,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![CardEffect::ReturningHomePointsPerNewbornIfWorkerReturns {
            space: Space::Fishing,
            points_per_newborn: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    });
    let mut hands = vec![vec!["A035".into()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut definitions = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "A035");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                definitions
                    .by_ref()
                    .take(if seat == 0 && kind == CardKind::MinorImprovement {
                        6
                    } else {
                        7
                    })
                    .map(|c| c.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 22,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let build = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1, 6],
            stables: vec![],
        },
    };
    for [first, second] in [
        [work(Space::Forest), work(Space::ReedBank)],
        [work(Space::Forest), work(Space::ReedBank)],
        [work(Space::Forest), work(Space::ReedBank)],
        [work(Space::Forest), work(Space::ReedBank)],
        [
            work(Space::DayLaborer),
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "A035".into(),
                },
            },
        ],
        [build, work(Space::GrainSeeds)],
    ] {
        let opponent_second = if first.space == Space::DayLaborer {
            Space::ReedBank
        } else {
            Space::DayLaborer
        };
        game.apply(first).unwrap();
        game.apply(work(Space::ClayPit)).unwrap();
        game.apply(second).unwrap();
        game.apply(work(opponent_second)).unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (7, 0));
    let owner = &game.public.players[0];
    assert_eq!((owner.family, owner.rooms(), owner.bonus_points), (2, 4, 0));
    assert!(owner.played_cards.iter().any(|c| c == "A035"));
    game
}

#[test]
fn a035_normal_growth_then_own_fishing_scores_without_a_fishing_newborn() {
    let mut game = setup();
    game.apply(work(Space::Fishing)).unwrap();
    game.apply(work(Space::ClayPit)).unwrap();
    game.apply(work(Space::FamilyGrowthWithRoom)).unwrap();
    assert_eq!(game.public.players[0].newborns, 1);
    assert_eq!(game.public.players[0].bonus_points, 0);
    let save = game.save_json().unwrap();
    let mut legacy: serde_json::Value = serde_json::from_str(&save).unwrap();
    let public = legacy["public"].as_object_mut().unwrap();
    public.remove("returning_home");
    public.remove("space_occupancy_ledger");
    let rebuilt = Game::load_json(&legacy.to_string()).unwrap();
    assert_eq!(rebuilt.save_json().unwrap(), save);
    let mut invalid: serde_json::Value = serde_json::from_str(&save).unwrap();
    let records = invalid["public"]["returning_home"]["placements"]
        .as_array_mut()
        .unwrap();
    let birth = records
        .iter_mut()
        .find(|p| p["is_newborn"] == true)
        .unwrap();
    birth["space"] = serde_json::json!("fishing");
    assert!(Game::load_json(&invalid.to_string()).is_err());
    game = rebuilt;
    game.apply(work(Space::DayLaborer)).unwrap();
    assert_eq!(game.public.round, 8);
    assert_eq!(game.public.players[0].bonus_points, 2);
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn a035_opponents_fishing_does_not_qualify_for_your_newborn() {
    let mut game = setup();
    game.apply(work(Space::DayLaborer)).unwrap();
    game.apply(work(Space::Fishing)).unwrap();
    game.apply(work(Space::FamilyGrowthWithRoom)).unwrap();
    assert_eq!(game.public.players[0].newborns, 1);
    game.apply(work(Space::ClayPit)).unwrap();
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(game.public.players[1].bonus_points, 0);
}

#[test]
fn a035_two_ordinary_births_and_the_fishing_worker_score_four() {
    let mut game = setup();
    for space in [
        Space::FamilyGrowthWithRoom,
        Space::DayLaborer,
        Space::Forest,
        Space::ClayPit,
    ] {
        game.apply(work(space)).unwrap();
    }
    assert_eq!(game.public.players[0].family, 3);
    while !game.available_spaces().contains(&Space::FamilyGrowthNoRoom) {
        let round = game.public.round;
        assert!(round < 14);
        while game.public.round == round {
            let available = game.available_spaces();
            let space = [
                Space::DayLaborer,
                Space::ClayPit,
                Space::Forest,
                Space::ReedBank,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .unwrap();
            game.apply(work(space)).unwrap();
        }
    }
    let round = game.public.round;
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].rooms(), 4);
    assert_eq!(game.public.players[0].bonus_points, 0);
    for space in [
        Space::FamilyGrowthWithRoom,
        Space::DayLaborer,
        Space::FamilyGrowthNoRoom,
        Space::ClayPit,
    ] {
        game.apply(work(space)).unwrap();
    }
    assert_eq!(game.public.players[0].newborns, 2);
    assert_eq!(game.public.players[0].bonus_points, 0);
    let save = game.save_json().unwrap();
    game = Game::load_json(&save).unwrap();
    game.apply(work(Space::Fishing)).unwrap();
    assert_eq!(game.public.round, round + 1);
    assert_eq!(game.public.players[0].family, 5);
    assert_eq!(game.public.players[0].bonus_points, 4);
    assert_eq!(game.public.players[1].bonus_points, 0);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}
