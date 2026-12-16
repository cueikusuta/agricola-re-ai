#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestGrainForBoar};
use agricola_re_ai::model::{Animal, Crop, Good, Space};
use harness::Scenario;

fn before_harvest(played: bool) -> (Scenario, Action) {
    let mut s = Scenario::new(4);
    s.set_round(4).set_good(0, Good::Food, 8);
    if played {
        s.place_played_card(0, "B165");
    }
    for cell in [2, 3, 4, 7] {
        s.set_field(0, cell, Some((Crop::Grain, 1)));
    }
    for space in [
        Space::Fishing,
        Space::ReedBank,
        Space::ClayPit,
        Space::Forest,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::TravelingPlayers,
    ] {
        s.must_apply(space, Detail::None);
    }
    (
        s,
        Action {
            space: Space::MeetingPlace,
            detail: Detail::None,
        },
    )
}

#[test]
fn standing_grain_only_and_legal_amounts_at_harvest_start() {
    for (cells, expected) in [
        (vec![], 0),
        (vec![2], 1),
        (vec![2, 3, 4], 2),
        (vec![2, 3, 4, 7], 3),
    ] {
        let (mut s, last) = before_harvest(true);
        let mut plans = vec![FeedingPlan::default(); 4];
        if expected > 0 {
            let mut destination = AnimalPlan::discard_all(Animal::Boar, expected - 1);
            destination.pet = true;
            plans[0].b165_exchange = Some(HarvestGrainForBoar {
                fields: cells.clone(),
                placement: destination,
            });
        }
        let stored_grain = s.good(0, Good::Grain);
        let before = s.game.save_json().unwrap();
        let preview = s.game.preview_harvest(&last, Some(&plans)).unwrap();
        assert_eq!(s.game.save_json().unwrap(), before);
        s.apply_with_feeding(last.space, last.detail, plans)
            .unwrap();
        assert_eq!(s.game.public.round, 5);
        assert_eq!(
            s.good(0, Good::Grain),
            stored_grain + 4 - cells.len() as u32
        );
        assert_eq!(s.player(0).pet, (expected > 0).then_some(Animal::Boar));
        assert_eq!(preview.players[0].supply, s.player(0).supply);
        assert_eq!(preview.players[0].pet, s.player(0).pet);
    }
}

#[test]
fn invalid_harvest_exchange_preserves_the_unfinished_action() {
    for (played, fields, placement) in [
        (false, vec![2], AnimalPlan::discard_all(Animal::Boar, 1)),
        (true, vec![2, 3], AnimalPlan::discard_all(Animal::Boar, 2)),
        (
            true,
            vec![2, 2, 3],
            AnimalPlan::discard_all(Animal::Boar, 2),
        ),
        (true, vec![9], AnimalPlan::discard_all(Animal::Boar, 1)),
        (true, vec![2], AnimalPlan::discard_all(Animal::Sheep, 1)),
        (true, vec![2], AnimalPlan::discard_all(Animal::Boar, 0)),
    ] {
        let (mut s, last) = before_harvest(played);
        let mut plans = vec![FeedingPlan::default(); 4];
        plans[0].b165_exchange = Some(HarvestGrainForBoar { fields, placement });
        let before = s.game.save_json().unwrap();
        assert!(s.game.preview_harvest(&last, Some(&plans)).is_err());
        assert!(s
            .apply_with_feeding(last.space, last.detail, plans)
            .is_err());
        assert_eq!(s.game.save_json().unwrap(), before);
    }
}

#[test]
fn game_provider_is_only_in_the_four_player_experimental_pool() {
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("B165")
        .is_none());
    for seats in 2..=4 {
        assert_eq!(
            card_set_for_game(seats, true).definition("B165").is_some(),
            seats == 4
        );
        assert!(card_set_for_game(seats, false).definition("B165").is_none());
    }
}

fn real_first_harvest(with_cube_cutter: bool) -> (Scenario, Action) {
    use agricola_re_ai::cards::CardKind;
    use agricola_re_ai::engine::Plant;
    use agricola_re_ai::model::{Config, Game};

    let set = card_set_for_game(4, true);
    let config = Config {
        players: 4,
        seed: 165,
        additional_action_space_enabled: false,
    };
    let mut hands = Game::with_cards(config.clone(), set.clone())
        .unwrap()
        .cards
        .hands;
    let required = if with_cube_cutter {
        &["B165", "C098"][..]
    } else {
        &["B165"][..]
    };
    for &card in required {
        let source = hands
            .iter()
            .position(|hand| hand.iter().any(|id| id == card));
        if source == Some(0) {
            continue;
        }
        let dst = hands[0]
            .iter()
            .position(|id| {
                !required.contains(&id.as_str())
                    && set.definition(id).unwrap().kind == CardKind::Occupation
            })
            .unwrap();
        let replaced = std::mem::replace(&mut hands[0][dst], card.into());
        if let Some(source) = source {
            let at = hands[source].iter().position(|id| id == card).unwrap();
            hands[source][at] = replaced;
        }
    }
    let mut s = Scenario {
        game: Game::with_cards_and_hands_with_start_player(config, set, hands, 1).unwrap(),
    };
    let opponents = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::DayLaborer,
        Space::Fishing,
        Space::TravelingPlayers,
        Space::Grove,
        Space::Hollow,
    ];
    let last = loop {
        let round = s.game.public.round;
        let owner = s.game.public.active_player == 0;
        let turn = s.game.public.workers_placed[0];
        if round == 4 && s.game.will_harvest_after_work() {
            assert!(owner);
            break Action {
                space: Space::MeetingPlace,
                detail: Detail::None,
            };
        }
        if owner {
            let (space, detail) = match (round, turn) {
                (1, 0) => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "B165".into(),
                    },
                ),
                (1, _) => (Space::Farmland, Detail::Plow { cell: 2 }),
                (2, 0) => (Space::GrainSeeds, Detail::None),
                (2, 1) if with_cube_cutter => (Space::Fishing, Detail::None),
                (3, 0) if with_cube_cutter => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "C098".into(),
                    },
                ),
                (3, 1) if with_cube_cutter => (Space::Forest, Detail::None),
                (4, 0) => (
                    Space::GrainUtilization,
                    Detail::Sow {
                        plantings: vec![Plant {
                            cell: 2,
                            crop: Crop::Grain,
                            extra: false,
                        }],
                        bake: 0,
                    },
                ),
                _ => (Space::GrainSeeds, Detail::None),
            };
            // On rounds 3/4 only one work choice is Grain Seeds; the second
            // uses any inexpensive board-space action that remains available.
            if s.game.available_spaces().contains(&space) {
                s.must_apply(space, detail);
                continue;
            }
            assert!(round >= 2, "unavailable {space:?} in R{round}");
        }
        let space = opponents
            .iter()
            .copied()
            .find(|space| {
                s.game.available_spaces().contains(space)
                    && !(with_cube_cutter
                        && ((round == 2 && *space == Space::Fishing)
                            || (round == 3 && *space == Space::Forest)))
            })
            .unwrap();
        s.must_apply(space, Detail::None);
    };
    (s, last)
}

fn real_boar_plans() -> Vec<FeedingPlan> {
    let mut placement = AnimalPlan::discard_all(Animal::Boar, 0);
    placement.pet = true;
    let mut plans = vec![FeedingPlan::default(); 4];
    plans[0].b165_exchange = Some(HarvestGrainForBoar {
        fields: vec![2],
        placement,
    });
    plans
}

#[test]
fn played_card_and_harvest_choice_survive_real_replay() {
    use agricola_re_ai::model::Game;
    let (mut s, last) = real_first_harvest(false);
    let untouched = s.game.save_json().unwrap();
    assert_eq!(
        Game::load_json(&untouched).unwrap().save_json().unwrap(),
        untouched
    );
    assert!(!untouched.contains("b165_exchange"));
    if let Some(path) = std::env::var_os("AGRICOLA_B165_WEB_FIXTURE") {
        let game: serde_json::Value = serde_json::from_str(&untouched).unwrap();
        let save = serde_json::json!({"format":"agricola-web-save","schema_version":1,
            "game":game, "session":{"mcts":false,"budget":8}});
        std::fs::write(path, serde_json::to_vec(&save).unwrap()).unwrap();
    }
    let plans = real_boar_plans();
    let preview = s.game.preview_harvest(&last, Some(&plans)).unwrap();
    assert_eq!(preview.players[0].pet, Some(Animal::Boar));
    s.apply_with_feeding(last.space, last.detail, plans)
        .unwrap();
    let accepted = s.game.save_json().unwrap();
    assert!(accepted.contains("b165_exchange"));
    assert_eq!(
        Game::load_json(&accepted).unwrap().save_json().unwrap(),
        accepted
    );
    assert_eq!(s.player(0).pet, Some(Animal::Boar));
}

#[test]
fn game_provider_choice_is_frozen_before_cube_cutter_and_not_repeated() {
    use agricola_re_ai::model::Config;
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let (s, last) = real_first_harvest(true);
    let initial = s.game.save_json().unwrap();
    let mut session = Session::new(Config::default()).unwrap();
    let game: serde_json::Value = serde_json::from_str(&initial).unwrap();
    session
        .import_save(&json!({
            "format":"agricola-web-save","schema_version":1,"game":game,
            "session":{"mcts":false,"budget":8}
        }))
        .unwrap();
    session
        .play(&json!({"space":last.space,"detail":last.detail}))
        .unwrap();
    let view = session.view();
    assert_eq!(view["decision"]["type"], "game_provider");
    let plans = real_boar_plans();
    session
        .resolve_decision(&json!({"game_provider":true,
            "decision_id":view["decision"]["decision_id"],"exchange":plans[0].b165_exchange
        }))
        .unwrap();
    let view = session.view();
    assert_eq!(view["decision"]["type"], "cube_cutter");
    session
        .resolve_decision(&json!({"cube_cutter":true,
            "decision_id":view["decision"]["decision_id"],"confirmed":true
        }))
        .unwrap();
    let view = session.view();
    assert_eq!(view["harvest"]["phase"], "feeding");
    assert_eq!(view["harvest"]["preview"]["players"][0]["pet"], "boar");
    assert_eq!(view["harvest"]["preview"]["players"][0]["bonus_points"], 1);
    let paused = view.clone();
    assert!(session
        .harvest(&json!({"cube_cutter":true,
            "decision_id":view["harvest"]["decision_id"],"feeding":plans[0]
        }))
        .is_err());
    assert_eq!(session.view(), paused);
    session
        .harvest(&json!({"cube_cutter":true,
            "decision_id":view["harvest"]["decision_id"],"feeding":FeedingPlan::default()
        }))
        .unwrap();
    let view = session.view();
    assert_eq!(view["harvest"]["phase"], "breeding");
    session
        .harvest(&json!({"cube_cutter":true,
            "decision_id":view["harvest"]["decision_id"],"breeding":{"births":[]}
        }))
        .unwrap();
    let view = session.view();
    assert_eq!(view["public"]["round"], 5);
    assert_eq!(view["public"]["players"][0]["pet"], "boar");
    assert_eq!(view["public"]["players"][0]["bonus_points"], 1);
    let after = session.export_save().unwrap();
    session.import_save(&after).unwrap();
    assert_eq!(session.export_save().unwrap(), after);
}
