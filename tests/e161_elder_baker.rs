//! E161 uses the same ordinary typed worker protocol as other card spaces.
use agricola_re_ai::cards::{card_set_for_game, major_via_minor_allowed, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Improvement, Space};

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

#[test]
fn e161_real_deal_owner_only_space_and_replay() {
    let set = card_set_for_game(2, true);
    assert!(set.definition("E161").is_some());
    let mut hands = vec![vec!["E161".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E161");
        for hand in &mut hands {
            let count = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(deck.by_ref().take(7 - count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 161,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    assert!(!game.legal_spaces().contains(&Space::ElderBaker));
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E161".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.card_action_spaces.space_for_card("E161"),
        Some(Space::ElderBaker)
    );
    assert!(major_via_minor_allowed(
        &game.card_set,
        &game.public.players[0].played_cards,
        Improvement::StoneOven
    ));
    assert!(!major_via_minor_allowed(
        &game.card_set,
        &game.public.players[0].played_cards,
        Improvement::ClayOven
    ));
    assert_eq!(game.public.active_player, 1);
    assert!(!game.legal_spaces().contains(&Space::ElderBaker));
    let saved = game.save_json().unwrap();
    assert!(game.apply(plain(Space::ElderBaker)).is_err());
    assert_eq!(game.save_json().unwrap(), saved);
    game.apply(plain(Space::Fishing)).unwrap();
    assert_eq!(game.public.active_player, 0);
    assert!(game.legal_spaces().contains(&Space::ElderBaker));
    let grain = game.public.players[0].supply.grain;
    game.apply(plain(Space::ElderBaker)).unwrap();
    assert_eq!(game.public.players[0].supply.grain, grain + 3);
    assert_eq!(game.public.workers_placed[0], 2);
    assert!(!game.legal_spaces().contains(&Space::ElderBaker));
    game.apply(plain(Space::DayLaborer)).unwrap();
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    assert!(game.legal_spaces().contains(&Space::ElderBaker));
    let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(loaded.public, game.public);
    assert_eq!(loaded.state_hash(), game.state_hash());
}
