use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::Space::{self, *};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

fn reach_owner(g: &mut Game) {
    for _ in 0..=8 {
        if g.public.active_player == 0 {
            return;
        }
        let legal = g.legal_spaces();
        let space = [
            Fishing,
            GrainSeeds,
            Hollow,
            Grove,
            Copse,
            DayLaborer,
            ResourceMarket,
        ]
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

fn start() -> Game {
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
        reach_owner(&mut game);
        game.apply(Action { space, detail }).unwrap();
    }
    reach_owner(&mut game);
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
