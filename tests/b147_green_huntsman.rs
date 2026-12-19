//! Ref #2346: printed card (https://agricola.cloudfree.jp/wp-content/uploads/B147.jpg).
//! The Lookout appendix, p.3, "The Card Text", resolves the unspecified source:
//! https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=3
//! The existing engine already models the action as one turn with an owner-only
//! optional follow-up. Reference: boardgame.io's official stages documentation,
//! https://github.com/boardgameio/boardgame.io/blob/main/docs/documentation/stages.md.
//! The same idea is tested here: resolving/declining the in-turn subchoice
//! completes the original turn. No external stage engine or ordering is copied.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use serde_json::json;

fn turn(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn start(players: usize, wheat: bool) -> Game {
    let set = card_set_for_game(players, true);
    assert!(set.definition("B147").is_some());
    let mut hands = vec![vec![]; players];
    hands[0].push("B147".into());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut definitions = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B147");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(definitions.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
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
            card_id: "B147".into(),
        },
    })
    .unwrap();
    while game.public.round < 2 {
        let owner = game.public.active_player == 0;
        let space = if owner && wheat {
            Space::GrainSeeds
        } else {
            let available = game.available_spaces();
            [
                Space::DayLaborer,
                Space::ClayPit,
                Space::ReedBank,
                Space::Fishing,
                Space::Forest,
                Space::Copse,
                Space::Grove,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .unwrap()
        };
        game.apply(turn(space)).unwrap();
        assert!(!game.has_pending());
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.grain, u32::from(wheat));
    game
}

fn confirm(confirmed: bool) -> PendingResolution {
    PendingResolution::Custom {
        payload: json!({"confirmed":confirmed}),
    }
}

#[test]
fn b147_pays_wheat_after_wood_space_resolves() {
    let combinations = [(3, Space::Forest), (4, Space::Copse), (3, Space::Grove)];
    for (players, space) in combinations {
        let mut game = start(players, true);
        assert!(game.available_spaces().contains(&space));
        let initial_wood = game.public.players[0].supply.wood;
        let gathered = game.public.accumulations[&space];
        assert!(gathered > 0);
        let market = game.public.animal_accumulations.clone();
        let Transition::Paused(offer) = game.apply_with_decisions(turn(space)).unwrap() else {
            panic!("{space:?}: no B147 choice");
        };
        assert_eq!(offer.player, 0);
        assert!(
            matches!(offer.kind, PendingKind::Custom { source_card, .. } if source_card == "B147")
        );
        assert_eq!(game.public.players[0].supply.wood, initial_wood + gathered);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
        let pending_save = game.save_json().unwrap();
        for accept in [false, true] {
            let mut next = Game::load_json(&pending_save).unwrap();
            assert_eq!(
                next.resolve_pending_and_resume(confirm(accept)).unwrap(),
                Transition::Completed
            );
            assert!(!next.has_pending());
            assert_eq!(next.public.active_player, 1);
            assert_eq!(next.public.workers_placed[0], 1);
            assert!(next.public.used.contains(&space));
            let player = &next.public.players[0];
            assert_eq!(player.supply.wood, initial_wood + gathered);
            assert_eq!(player.supply.grain, u32::from(!accept));
            assert_eq!(player.animal_count(Animal::Boar), u32::from(accept));
            assert_eq!(next.public.animal_accumulations, market);
            let save = next.save_json().unwrap();
            assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        }
        let mut next = start(players, true);
        assert_eq!(
            next.apply_with_decisions(turn(Space::DayLaborer)).unwrap(),
            Transition::Completed
        );
        assert_eq!(
            next.apply_with_decisions(turn(space)).unwrap(),
            Transition::Completed
        );
        assert_eq!(next.public.players[0].supply.grain, 1);
        assert_eq!(next.public.players[0].animal_count(Animal::Boar), 0);
    }
}

#[test]
fn b147_no_trigger_when_wheat_is_zero_and_space_use_still_completes() {
    assert!(card_set_for_game(2, true).definition("B147").is_none());
    for (players, space) in [(3, Space::Forest), (4, Space::Copse), (3, Space::Grove)] {
        let mut game = start(players, false);
        let initial_wood = game.public.players[0].supply.wood;
        let pile = game.public.accumulations[&space];
        assert_eq!(
            game.apply_with_decisions(turn(space)).unwrap(),
            Transition::Completed
        );
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&space));
        assert_eq!(game.public.players[0].supply.wood, initial_wood + pile);
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
        let save = game.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
    }
}
