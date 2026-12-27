//! C096 scenario tests through real Game::apply paths (Issue #3720).
use crate::cards::per_card_generated::c096::card_definition;
use crate::cards::{
    card_set_for_game, verified_band_c_cards, verified_basic_card_set, CardDefinition, CardKind,
    CardSet, PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, RoundCard, Space};
use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};
const MINOR_A: &str = "C096MINORA";
const MINOR_B: &str = "C096MINORB";
fn free_minor(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}
fn filler(kind: CardKind, i: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("C096F{}-{}", kind as u8, i),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}
fn game_set() -> CardSet {
    let mut defs = vec![card_definition(), free_minor(MINOR_A), free_minor(MINOR_B)];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for i in 0..11 {
            defs.push(filler(kind, i));
        }
    }
    let set = CardSet { definitions: defs };
    set.validate(2).expect("C096 scenario set valid");
    set
}
fn hands() -> Vec<Vec<String>> {
    let occ = |r: std::ops::Range<usize>| {
        r.map(|i| format!("C096F{}-{}", CardKind::Occupation as u8, i))
            .collect::<Vec<_>>()
    };
    let min = |r: std::ops::Range<usize>| {
        r.map(|i| format!("C096F{}-{}", CardKind::MinorImprovement as u8, i))
            .collect::<Vec<_>>()
    };
    let mut s0 = vec!["C096".to_string()];
    s0.extend(occ(0..6));
    s0.push(MINOR_A.to_string());
    s0.push(MINOR_B.to_string());
    s0.extend(min(0..5));
    let mut s1 = occ(6..11);
    s1.extend(min(5..11));
    while s0.len() < 14 {
        s0.push(format!("C096F1-extra{}", s0.len()));
    }
    while s1.len() < 14 {
        s1.push(format!("C096F2-extra{}", s1.len()));
    }
    vec![s0, s1]
}
fn game_with_c096_played(food: u32) -> Game {
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3720,
            additional_action_space_enabled: false,
        },
        game_set(),
        hands(),
        0,
    )
    .expect("setup");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C096".to_string(),
        },
    })
    .expect("C096 playable");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "C096"));
    game.public.players[0].supply.set(Good::Food, food);
    game.public.active_player = 0;
    game
}
fn ensure_major_revealed(game: &mut Game) {
    if game.public.revealed.contains(&RoundCard::MajorImprovement) {
        return;
    }
    let pos = game
        .hidden_round_deck
        .iter()
        .position(|c| *c == RoundCard::MajorImprovement)
        .expect("major stage1");
    let prev = game.public.revealed[0];
    game.public.revealed[0] = RoundCard::MajorImprovement;
    game.hidden_round_deck[pos] = prev;
    game.public.accumulations.remove(&Space::from(prev));
    game.public.animal_accumulations.remove(&Space::from(prev));
}
fn played_minors(game: &Game) -> usize {
    [MINOR_A, MINOR_B]
        .iter()
        .filter(|m| game.public.players[0].played_cards.iter().any(|c| c == **m))
        .count()
}
fn pending_minor_pos(game: &Game) -> usize {
    let p = game.pending.as_ref().expect("C096 pending");
    match &p.kind {
        PendingKind::MajorOrMinorImprovementAction {
            source_card,
            options,
            declinable,
            ..
        } => {
            assert_eq!(source_card, "C096");
            assert!(*declinable);
            options
                .iter()
                .position(|o| matches!(o, MajorOrMinorOption::Minor { .. }))
                .expect("a repeat minor is offered")
        }
        other => panic!("expected repeat decision, got {other:?}"),
    }
}
#[test]
fn c096_meeting_place_repeat_pays_food_and_plays_second_minor() {
    let mut game = game_with_c096_played(1);
    let t = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: MINOR_A.to_string(),
            },
        })
        .expect("first minor");
    assert!(matches!(t, Transition::Paused(_)), "repeat offered: {t:?}");
    assert_eq!(played_minors(&game), 1);
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        1,
        "repeat fee not charged before acceptance"
    );
    let pos = pending_minor_pos(&game);
    let t = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(pos),
        })
        .expect("repeat resolves");
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        0,
        "acceptance pays exactly 1 food"
    );
    assert_eq!(played_minors(&game), 2, "second minor played by the repeat");
    assert!(matches!(t, Transition::Completed | Transition::Paused(_)));
}
#[test]
fn c096_declining_repeat_charges_no_food() {
    let mut game = game_with_c096_played(2);
    let t = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: MINOR_A.to_string(),
            },
        })
        .expect("first minor");
    assert!(matches!(t, Transition::Paused(_)));
    game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
        option: None,
    })
    .expect("decline");
    assert_eq!(played_minors(&game), 1);
    assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
}
#[test]
fn c096_no_food_no_repeat_offer() {
    let mut game = game_with_c096_played(0);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: MINOR_A.to_string(),
        },
    })
    .expect("first minor without repeat budget");
    assert!(game.pending.is_none());
    assert_eq!(played_minors(&game), 1);
}
#[test]
fn c096_major_space_repeat_offered_and_unrelated_space_silent() {
    // Unrelated space: no offer even with food and minors in hand.
    let mut g2 = game_with_c096_played(1);
    g2.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("forest");
    assert!(g2.pending.is_none(), "other spaces never offer the repeat");
    // Major-or-Minor space: first minor, then food-paid repeat offer.
    ensure_major_revealed(&mut game_with_c096_played(1));
    let mut game = game_with_c096_played(1);
    ensure_major_revealed(&mut game);
    let t = game
        .apply_with_decisions(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: MINOR_A.to_string(),
            },
        })
        .expect("major-space minor");
    assert!(
        matches!(t, Transition::Paused(_)),
        "major-space repeat: {t:?}"
    );
    let pos = pending_minor_pos(&game);
    game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
        option: Some(pos),
    })
    .expect("repeat");
    assert_eq!(played_minors(&game), 2);
    assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
}
#[test]
fn c096_unplayed_owner_never_triggers() {
    // C096 not in played area: ordinary MeetingPlace play, no repeat offer.
    let mut game = game_with_c096_played(1);
    game.public.players[0].played_cards.retain(|c| c != "C096");
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: MINOR_A.to_string(),
        },
    })
    .expect("minor plays normally");
    assert!(game.pending.is_none());
    assert_eq!(played_minors(&game), 1);
    assert_eq!(game.public.players[0].supply.get(Good::Food), 1);
}
#[test]
fn c096_card_definition_is_registered() {
    // C096 is a C-deck occupation reachable through verified_band_c_cards
    // (its C-prefixed per-card chain) and the default registry deal pool;
    // eligible at 2/3/4 players per spec/ledger, but kept out of the
    // built-in A/B two-player basic preset.
    assert_eq!(
        verified_band_c_cards()
            .iter()
            .filter(|c| c.id == "C096")
            .count(),
        1,
        "C096 chained into verified_band_c_cards exactly once"
    );
    for players in [2usize, 3, 4] {
        assert!(
            card_set_for_game(players, true)
                .definition("C096")
                .is_some(),
            "C096 dealt at {players} players"
        );
    }
    assert!(
        verified_basic_card_set(2)
            .expect("two-player base set")
            .definition("C096")
            .is_none(),
        "C096 stays out of the A/B basic preset"
    );
    assert!(
        crate::registry::default_registry()
            .get_by_external("C096")
            .is_some(),
        "C096 registered in the default registry"
    );
}
