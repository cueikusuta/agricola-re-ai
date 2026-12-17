//! Non-events must not ask the owner to choose an order or consume a card use.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn lessons(card: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card.into(),
        },
    }
}

fn deal() -> Game {
    let set = card_set_for_game(2, true);
    let held = ["D092", "B109", "A103", "A116"];
    let mut hands: Vec<Vec<String>> = vec![held.map(String::from).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut remaining = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !held.contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::Occupation {
                7 - held.len()
            } else {
                7
            };
            hand.extend(remaining.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 22,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn round_five() -> Game {
    let mut game = deal();
    for (first, second) in [
        (lessons("D092"), Space::Forest),
        (lessons("B109"), Space::DayLaborer),
        (lessons("A103"), Space::DayLaborer),
        (plain(Space::GrainSeeds), Space::DayLaborer),
    ] {
        for action in [
            first,
            plain(Space::ReedBank),
            plain(second),
            plain(Space::ClayPit),
        ] {
            game.apply(action).unwrap();
        }
    }
    assert_eq!((game.public.round, game.public.active_player), (5, 0));
    assert_eq!(game.public.players[0].rooms(), 2);
    assert_eq!(game.public.players[0].family, 2);
    game
}

fn assert_reload(game: &Game) {
    let save = game.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn one_shot_decline_of_paper_maker_replays_without_spurious_order() {
    let mut game = round_five();
    assert_reload(&game);
    game.apply(lessons("A116")).unwrap();
    assert_reload(&game);
}

#[test]
fn manual_paper_maker_is_the_only_choice_when_other_effects_do_not_apply() {
    for confirmed in [false, true] {
        let mut game = round_five();
        let before = game.public.players[0].supply.clone();
        let Transition::Paused(p) = game.apply_with_decisions(lessons("A116")).unwrap() else {
            panic!("B109 expected")
        };
        assert!(
            matches!(&p.kind, PendingKind::Custom { source_card, .. } if source_card == "B109"),
            "{:?}",
            p.kind
        );
        let result = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":confirmed}),
            })
            .unwrap();
        assert!(matches!(result, Transition::Completed), "{result:?}");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, before.wood - u32::from(confirmed));
        assert_eq!(
            owner.supply.food,
            before.food - 1 + 3 * u32::from(confirmed)
        );
        assert!(!game.public.card_uses.contains_key("D092:WorkerPlaced"));
        assert!(!game.public.card_uses.contains_key("A103:WorkerPlaced"));
        assert_reload(&game);
    }
}

#[test]
fn real_food_accumulation_still_fires_without_order_when_house_full() {
    let mut game = round_five();
    let reed = game.public.players[0].supply.reed;
    let result = game.apply_with_decisions(plain(Space::Fishing)).unwrap();
    assert!(matches!(result, Transition::Completed), "{result:?}");
    assert_eq!(game.public.players[0].supply.reed, reed + 1);
    assert_reload(&game);
}

#[test]
fn a_spare_room_and_real_accumulation_still_offer_both_orders() {
    let mut g = deal();
    for (first, second) in [
        (lessons("D092"), plain(Space::DayLaborer)),
        (plain(Space::Forest), plain(Space::ReedBank)),
        (
            lessons("A103"),
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            },
        ),
        (lessons("B109"), plain(Space::Fishing)),
    ] {
        for action in [
            first,
            plain(Space::GrainSeeds),
            second,
            plain(Space::ClayPit),
        ] {
            g.apply(action).unwrap();
        }
    }
    assert_eq!((g.public.round, g.public.players[0].rooms()), (5, 3));
    let veg = g.public.players[0].supply.vegetable;
    let Transition::Paused(order) = g.apply_with_decisions(plain(Space::Fishing)).unwrap() else {
        panic!("order expected");
    };
    let PendingKind::ChooseTriggerOrder { triggers, .. } = order.kind else {
        panic!("both D092 and A103 should trigger")
    };
    assert_eq!(
        triggers.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(),
        ["D092", "A103"]
    );
    assert_reload(&g);
    for chosen_order in [vec![0, 1], vec![1, 0]] {
        let mut branch = Game::load_json(&g.save_json().unwrap()).unwrap();
        let Transition::Paused(growth) = branch
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order })
            .unwrap()
        else {
            panic!("D092 expected")
        };
        assert!(
            matches!(growth.kind, PendingKind::Custom { source_card, .. } if source_card == "D092")
        );
        let end = branch
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":true}),
            })
            .unwrap();
        assert!(matches!(end, Transition::Completed));
        assert_eq!(branch.public.players[0].family, 3);
        assert_eq!(branch.public.players[0].supply.vegetable, veg + 1);
        assert_reload(&branch);
    }
}
