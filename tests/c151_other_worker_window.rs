//! #2275 regression for the existing cross-seat worker-effect vocabulary.
//! Compare boardgame.io stages: https://github.com/boardgameio/boardgame.io/blob/main/docs/documentation/stages.md
//! Keep actor and effect owner distinct within one turn; reuse Agricola pending
//! and replay rather than importing the stage scheduler or a turn switch.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, Space};
use agricola_re_ai::pending::{PendingResolution, Transition};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn started(receiver: usize, actor: usize) -> Game {
    let mut set = card_set_for_game(4, true);
    for (id, effect) in [
        (
            "Z2275",
            CardEffect::AfterOtherPlayerWorkerGain {
                space: Space::GrainUtilization,
                good: Good::Wood,
                amount: 1,
            },
        ),
        (
            "Z2276",
            CardEffect::AfterWorkerOptionalBundleGain {
                space: Space::GrainUtilization,
                owner_goods: vec![(Good::Clay, 1)],
                others_good: Good::Food,
                others_amount: 1,
            },
        ),
    ] {
        set.definitions.push(CardDefinition {
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![effect],
        });
    }
    let mut hands: Vec<Vec<String>> = vec![vec![]; 4];
    hands[receiver].push("Z2275".into());
    hands[actor].push("Z2276".into());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut definitions = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !c.id.starts_with("Z227"));
        for hand in &mut hands {
            let n = 7 - if kind == CardKind::Occupation {
                hand.iter().filter(|id| id.starts_with("Z227")).count()
            } else {
                0
            };
            hand.extend(definitions.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn occupation(space: Space, card: &str) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupation {
            card_id: card.into(),
        },
    }
}
fn filler(game: &mut Game) {
    let available = game.available_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ReedBank,
        Space::ClayPit,
        Space::Grove,
        Space::Hollow,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .find(|s| available.contains(s))
    .unwrap();
    game.apply(work(space)).unwrap();
}
fn sow() -> Action {
    Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    }
}
fn reach_utilization(game: &mut Game, actor: usize) {
    while game.public.active_player != actor
        || !game.available_spaces().contains(&Space::GrainUtilization)
    {
        assert!(game.public.round <= 4);
        filler(game);
    }
}

#[test]
fn c151_vocabulary_reaches_the_other_owner_even_if_active_worker_pauses() {
    let mut game = started(0, 1);
    game.apply(occupation(Space::Lessons, "Z2275")).unwrap();
    game.apply(occupation(Space::ExtraLessons, "Z2276"))
        .unwrap();
    filler(&mut game);
    filler(&mut game);
    filler(&mut game);
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    filler(&mut game);
    filler(&mut game);
    filler(&mut game);
    game.apply(work(Space::GrainSeeds)).unwrap();
    reach_utilization(&mut game, 1);
    let wood = game.public.players[0].supply.wood;
    let Transition::Paused(_decision) = game.apply_with_decisions(sow()).unwrap() else {
        panic!("actor should pause after sowing")
    };
    assert_eq!(game.public.players[0].supply.wood, wood + 1);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"confirmed": false}),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, wood + 1);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

#[test]
fn c151_vocabulary_does_not_reward_the_owners_own_grain_utilization() {
    let mut game = started(0, 1);
    game.apply(occupation(Space::Lessons, "Z2275")).unwrap();
    for _ in 0..3 {
        filler(&mut game);
    }
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    for _ in 0..3 {
        filler(&mut game);
    }
    game.apply(work(Space::GrainSeeds)).unwrap();
    reach_utilization(&mut game, 0);
    let wood = game.public.players[0].supply.wood;
    game.apply(sow()).unwrap();
    assert_eq!(game.public.players[0].supply.wood, wood);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

#[test]
fn c151_vocabulary_preserves_the_existing_e066_single_seat_dispatch() {
    use agricola_re_ai::cards::CardState;
    use agricola_re_ai::model::Player;
    let set = card_set_for_game(4, true);
    assert!(set.definition("E066").is_some());
    let mut players = [Player::new(0, 0)];
    players[0].played_cards.push("E066".into());
    agricola_re_ai::card_events::dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut CardState::default(),
        &mut players,
        &mut Vec::new(),
        &mut Default::default(),
        1,
        0,
        &Default::default(),
        &mut Default::default(),
        &Default::default(),
        &mut 64,
        &mut Default::default(),
        &mut Default::default(),
        &Default::default(),
        &mut None,
        false,
        &mut Default::default(),
    )
    .unwrap();
    assert_eq!(players[0].supply.grain, 1);
}
