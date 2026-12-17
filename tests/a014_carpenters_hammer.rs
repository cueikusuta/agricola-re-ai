use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::Space::{self, *};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

fn reach_owner_with_start_change(g: &mut Game, other_starter: bool) {
    for _ in 0..=8 {
        if g.public.active_player == 0 {
            return;
        }
        let legal = g.legal_spaces();
        let mut candidates = vec![
            Fishing,
            GrainSeeds,
            Hollow,
            Grove,
            Copse,
            DayLaborer,
            ResourceMarket,
            ClayPit,
            Forest,
            VegetableSeeds,
        ];
        if other_starter && g.public.round == 3 && g.public.active_player == 1 {
            candidates.insert(0, MeetingPlace);
        }
        let space = candidates
            .into_iter()
            .find(|s| legal.contains(s))
            .expect("filler seat");
        g.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    panic!("owner did not get a turn");
}

fn reach_owner(g: &mut Game) {
    reach_owner_with_start_change(g, false);
}

fn start() -> Game {
    start_with_other_starter(false)
}

fn start_with_other_starter(other_starter: bool) -> Game {
    let set = card_set_for_game(4, true);
    let mut hands = vec![Vec::new(); 4];
    for (kind, required) in [
        (CardKind::Occupation, "A149"),
        (CardKind::MinorImprovement, "A014"),
    ] {
        let mut ids: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind)
            .map(|card| card.id.clone())
            .collect();
        let index = ids.iter().position(|id| id == required).unwrap();
        ids.swap(0, index);
        if kind == CardKind::Occupation {
            let extender = ids.iter().position(|id| id == "C128").unwrap();
            ids.swap(1, extender);
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend_from_slice(&ids[seat * 7..(seat + 1) * 7]);
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (Forest, Detail::None),
        (
            MeetingPlace,
            Detail::PlayMinor {
                card_id: "A014".into(),
            },
        ),
        (
            Lessons,
            Detail::PlayOccupation {
                card_id: "A149".into(),
            },
        ),
        (Forest, Detail::None),
        (ReedBank, Detail::None),
        (Forest, Detail::None),
    ] {
        reach_owner_with_start_change(&mut game, other_starter);
        game.apply(Action { space, detail }).unwrap();
    }
    reach_owner_with_start_change(&mut game, other_starter);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].supply.wood, 8);
    assert_eq!(game.public.players[0].supply.reed, 3);
    game
}

fn saved(g: &Game) -> String {
    let json = g.save_json().unwrap();
    assert_eq!(Game::load_json(&json).unwrap().save_json().unwrap(), json);
    json
}

fn build(space: Space, rooms: Vec<usize>) -> Action {
    Action {
        space,
        detail: Detail::Build {
            rooms,
            stables: vec![],
        },
    }
}

#[test]
fn a014_real_farm_expansion_uses_the_discount_before_charging() {
    let mut g = start();
    let before = saved(&g);
    assert!(g.apply(build(FarmExpansion, vec![1, 14])).is_err());
    assert_eq!(saved(&g), before);
    g.apply(build(FarmExpansion, vec![1, 2])).unwrap();
    assert_eq!(g.public.players[0].rooms(), 4);
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.reed, 1);
    saved(&g);
}

#[test]
fn a014_real_a149_grant_combines_reed_discounts_and_replays() {
    let mut g = start();
    let Transition::Paused(pending) = g
        .apply_with_decisions(Action {
            space: TravelingPlayers,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("A149 did not open its decision")
    };
    assert!(matches!(pending.kind, PendingKind::BuildRooms { .. }));
    let before = saved(&g);
    assert!(g
        .resolve_pending_and_resume(PendingResolution::BuildRooms { sites: vec![1, 14] })
        .is_err());
    assert_eq!(saved(&g), before);
    g.resolve_pending_and_resume(PendingResolution::BuildRooms { sites: vec![1, 2] })
        .unwrap();
    assert_eq!(g.public.players[0].rooms(), 4);
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.reed, 3);
    saved(&g);
}

#[test]
fn a014_a149_in_round_six_uses_c128_for_both_default_and_settlement() {
    let mut g = start();
    for (space, detail) in [
        (
            Lessons,
            Detail::PlayOccupation {
                card_id: "C128".into(),
            },
        ),
        (
            FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![14],
            },
        ),
        (Fishing, Detail::None),
        (DayLaborer, Detail::None),
    ] {
        reach_owner(&mut g);
        g.apply(Action { space, detail }).unwrap();
    }
    reach_owner(&mut g);
    assert_eq!(g.public.round, 6);
    assert_eq!(g.public.players[0].supply.wood, 6);
    let reed = g.public.players[0].supply.reed;
    let Transition::Paused(pending) = g
        .apply_with_decisions(Action {
            space: TravelingPlayers,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("A149 did not open its decision in R6")
    };
    let PendingKind::BuildRooms { default_sites, .. } = pending.kind else {
        panic!("A149 did not offer rooms")
    };
    assert_eq!(default_sites.len(), 2);
    g.resolve_pending_and_resume(PendingResolution::BuildRooms {
        sites: default_sites,
    })
    .unwrap();
    assert_eq!(g.public.players[0].rooms(), 4);
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.reed, reed);
    saved(&g);
}

#[test]
fn a014_web_preserves_a149_choice_on_the_last_worker_before_harvest() {
    use agricola_re_ai::web::Session;
    use serde_json::json;
    let mut g = start_with_other_starter(true);
    g.apply(Action {
        space: DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    reach_owner(&mut g);
    assert!(g.will_harvest_after_work());
    assert_eq!(g.public.players[0].rooms(), 2);

    let mut session = Session::new(g.config.clone()).unwrap();
    let mut wrapper = session.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&g.save_json().unwrap()).unwrap();
    session.import_save(&wrapper).unwrap();
    session
        .play(&json!({"space":"traveling_players","detail":"None"}))
        .unwrap();
    let view = session.view();
    let offer = &view["decision"];
    assert_eq!(offer["type"], "build_rooms");
    assert_eq!(offer["default_sites"].as_array().unwrap().len(), 2);
    let mut cancelled = session.clone();
    cancelled
        .resolve_decision(&json!({"decision_id": offer["decision_id"], "cancel": true}))
        .unwrap();
    assert_eq!(cancelled.export_save().unwrap()["game"], wrapper["game"]);
    session
        .resolve_decision(&json!({"decision_id": offer["decision_id"], "sites": []}))
        .unwrap();
    assert!(session.view()["decision"].is_null());
}
