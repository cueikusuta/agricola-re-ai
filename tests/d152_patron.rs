//! D152 Patron: the owner receives food before paying for each later occupation.
use agricola_re_ai::cards::{card_set_for_game, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{CostSubstitutionEntry, CostSubstitutionPlan, Good, Space};
use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy, SimpleDetails};
use agricola_re_ai::{Config, Game};

const PATRON: &str = "D152";

fn game(set: CardSet, minor: &str) -> Game {
    let ids = |kind| {
        set.definitions
            .iter()
            .filter(|card| card.kind == kind)
            .map(|card| card.id.clone())
            .collect::<Vec<_>>()
    };
    let mut occupations = ids(CardKind::Occupation);
    let mut minors = ids(CardKind::MinorImprovement);
    // Include D141 among the remaining occupations in both B003 hands.
    // Seat 1 holds D146 for the opponent control.
    for (slot, id) in [
        (0, "D143"),
        (1, PATRON),
        (2, "D144"),
        (3, "D164"),
        (4, "D141"),
        (5, "E107"),
        (6, "E117"),
        (7, "D146"),
    ] {
        let index = occupations.iter().position(|s| s == id).expect(id);
        occupations.swap(slot, index);
    }
    for (slot, id) in [minor, "B003"].into_iter().enumerate() {
        let index = minors.iter().position(|s| s == id).unwrap();
        minors.swap(slot, index);
    }
    let hands = (0..4)
        .map(|seat| {
            let first = seat * 7;
            occupations[first..first + 7]
                .iter()
                .chain(&minors[first..first + 7])
                .cloned()
                .collect()
        })
        .collect();
    let config = Config {
        players: 4,
        seed: 2,
        ..Config::default()
    };
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap()
}

fn occupation(space: Space, id: &str) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}

fn fillers(g: &mut Game, spaces: [Space; 3]) {
    for space in spaces {
        g.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
}

fn round_two(second: &str) -> Game {
    let mut g = game(card_set_for_game(4, true), "D066");
    // The starter's two food pay two fees. Nobody receives food for the
    // first occupation or for playing Patron itself.
    assert_eq!(g.public.players[0].supply.food, 2);
    g.apply(occupation(Space::ExtraLessons, "D143")).unwrap();
    assert_eq!(g.public.players[0].supply.food, 1);
    fillers(&mut g, [Space::Forest, Space::ClayPit, Space::ReedBank]);
    g.apply(occupation(Space::Lessons, second)).unwrap();
    assert_eq!(g.public.players[0].supply.food, 0);
    fillers(&mut g, [Space::Grove, Space::Copse, Space::Fishing]);
    assert_eq!((g.public.round, g.public.active_player), (2, 0));
    assert_eq!(g.public.players[0].supply.food, 0);
    g
}

fn assert_replay(g: &Game) {
    let saved = g.save_json().unwrap();
    let recovered = Game::load_json(&saved).unwrap();
    assert!(recovered.save_json().unwrap() == saved);
    assert_eq!(recovered.state_hash(), g.state_hash());
    assert_eq!(recovered.log.events, g.log.events);
}

#[test]
fn only_in_four_player_experiments_and_never_funds_its_own_play() {
    for n in 2..=4 {
        assert!(card_set_for_game(n, false).definition(PATRON).is_none());
        assert_eq!(
            card_set_for_game(n, true).definition(PATRON).is_some(),
            n == 4
        );
    }
    let mut initial = game(card_set_for_game(4, true), "D066");
    initial.apply(occupation(Space::Lessons, PATRON)).unwrap();
    assert_eq!(initial.public.players[0].supply.food, 2);
    let mut unplayed = round_two("D164");
    let before = unplayed.save_json().unwrap();
    for space in [Space::Lessons, Space::ExtraLessons] {
        assert!(unplayed.available_spaces().contains(&space));
        assert!(!unplayed.legal_spaces().contains(&space));
        assert!(unplayed.detail_hints(space).occupations.is_empty());
        for id in [PATRON, "D144"] {
            let a = occupation(space, id);
            assert!(unplayed.validate_action(&a).is_err());
            assert!(unplayed.apply(a).is_err());
            assert!(unplayed.save_json().unwrap() == before);
        }
    }
}

#[test]
fn zero_food_enables_each_lessons_space_and_every_later_occupation() {
    let initial = round_two(PATRON);
    let saved = initial.save_json().unwrap();
    for (space, fee) in [(Space::Lessons, 1), (Space::ExtraLessons, 2)] {
        let mut g = Game::load_json(&saved).unwrap();
        let action = occupation(space, "D144");
        assert!(g.legal_spaces().contains(&space));
        assert!(g
            .detail_hints(space)
            .occupations
            .iter()
            .any(|id| id == "D144"));
        g.validate_action(&action).unwrap();
        let obs = g.observation(0).unwrap();
        for suggestion in [
            SimpleDetails.produce(&obs, space),
            CardChoiceDetails.produce(&obs, space),
        ] {
            g.validate_action(&suggestion.expect("policy can afford lessons"))
                .unwrap();
        }
        assert!(g.save_json().unwrap() == saved);
        g.apply(action).unwrap();
        assert_eq!(g.public.players[0].supply.food, 2 - fee);
        assert_replay(&g);
        fillers(&mut g, [Space::Forest, Space::ClayPit, Space::ReedBank]);
        let other = if space == Space::Lessons {
            Space::ExtraLessons
        } else {
            Space::Lessons
        };
        g.apply(occupation(other, "D141")).unwrap();
        assert_eq!(g.public.players[0].supply.food, 1);
        assert_replay(&g);
    }
}

#[test]
fn no_credit_for_a_minor_or_other_player_and_no_partial_payment_on_failure() {
    let mut g = round_two(PATRON);
    let before = g.save_json().unwrap();
    let invalid = Action {
        space: Space::Lessons,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(occupation(Space::Lessons, "D144").detail),
            plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                material_from: Good::Food,
                material_to: Good::Wood,
                amount: 1,
            }]),
        },
    };
    for action in [
        invalid,
        occupation(Space::Lessons, "D146"),
        occupation(Space::Lessons, "D066"),
    ] {
        assert!(g.validate_action(&action).is_err());
        assert!(g.apply_with_decisions(action).is_err());
        assert!(g.save_json().unwrap() == before);
    }
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D066".into(),
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.food, 0);
    assert_eq!(g.public.active_player, 1);
    let other = g.public.players[1].supply.food;
    g.apply(occupation(Space::ExtraLessons, "D146")).unwrap();
    assert_eq!(g.public.players[1].supply.food, other - 1);
    assert_eq!(g.public.players[0].supply.food, 0);
    assert_replay(&g);
}

#[test]
fn moonshine_uses_the_same_credit_only_for_a_played_occupation() {
    // Credit is independent of which remaining occupation is drawn.
    // Only the occupation, not the minor or a passed card, triggers Patron.
    for (second, paid) in [("D164", false), (PATRON, true)] {
        let mut g = round_two(second);
        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B003".into(),
            },
        };
        let pre = g.save_json().unwrap();
        g.validate_action(&action).unwrap();
        assert!(g.save_json().unwrap() == pre);
        let before = g.cards.hands[0].clone();
        g.apply(action).unwrap();
        let mut removed = before
            .iter()
            .filter(|id| !g.cards.hands[0].contains(id))
            .filter(|id| g.card_set.definition(id).unwrap().kind == CardKind::Occupation);
        let drawn = removed.next().expect("one drawn occupation");
        assert!(removed.next().is_none());
        let p = &g.public.players[0];
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.supply.grain, u32::from(paid && drawn == "D141"));
        assert_eq!(p.played_cards.contains(drawn), paid);
        assert_eq!(g.cards.hands[1].contains(drawn), !paid);
        assert!(g.cards.hands[1].iter().any(|id| id == "B003"));
        assert!(!g.cards.hands[0].iter().any(|id| id == "B003"));
        assert_replay(&g);
    }
}

#[test]
fn credit_is_atomic_and_repeats_on_each_free_occupation() {
    use agricola_re_ai::cards::{can_play, play};
    use agricola_re_ai::model::Player;
    let set = card_set_for_game(4, true);
    let mut p = Player::new(0, 0);
    let mut hand = ["D143", PATRON, "D144", "D140", "D141", "D066"]
        .map(String::from)
        .to_vec();
    let kind = CardKind::Occupation;
    play(&set, &mut hand, &mut p, "D143", kind, 1, 0).unwrap();
    play(&set, &mut hand, &mut p, PATRON, kind, 2, 0).unwrap();
    assert_eq!(p.supply.food, 0);
    let before = p.clone();
    let cards_before = hand.clone();
    assert!(!can_play(&set, set.definition("D144").unwrap(), &p, 3, 3));
    assert!(play(&set, &mut hand, &mut p, "D144", kind, 3, 3).is_err());
    assert_eq!(p, before);
    assert_eq!(hand, cards_before);
    for (round, id) in [(3, "D144"), (4, "D140"), (5, "D141")] {
        play(&set, &mut hand, &mut p, id, kind, round, 0).unwrap();
    }
    assert_eq!(p.supply.food, 6);
    play(
        &set,
        &mut hand,
        &mut p,
        "D066",
        CardKind::MinorImprovement,
        6,
        0,
    )
    .unwrap();
    assert_eq!(p.supply.food, 6);
}

#[test]
fn free_occupation_from_a_round_marker_credits_once_and_replays() {
    use agricola_re_ai::cards::{CardEffect, RoundSpaceTargets};
    use agricola_re_ai::model::{RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};
    use agricola_re_ai::pending::{PendingResolution, Transition};
    // Only the round marker is a fixture. The Patron, other occupation,
    // placement, cost and resume paths are the production rules.
    let mut set = card_set_for_game(4, true);
    let marker = "fixture-free-occupation";
    set.definitions.push(agricola_re_ai::cards::CardDefinition {
        id: marker.into(),
        cost: vec![],
        points: 0,
        kind: CardKind::MinorImprovement,
        use_limit: None,
        post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![1]),
            payloads: vec![RoundSpacePayload::Marker],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::FreeOccupation],
            }),
            from_supply: false,
        }],
    });
    let mut g = game(set, marker);
    g.apply(occupation(Space::Lessons, PATRON)).unwrap();
    fillers(&mut g, [Space::Forest, Space::ClayPit, Space::ReedBank]);
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: marker.into(),
        },
    })
    .unwrap();
    for space in [Space::Grove, Space::Copse] {
        g.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert!(matches!(
        g.apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None
        })
        .unwrap(),
        Transition::Paused(_)
    ));
    let before = g.public.players[0].supply.food;
    let pending = g.save_json().unwrap();
    for accept in [false, true] {
        let mut resumed = Game::load_json(&pending).unwrap();
        let detail = accept.then(|| Detail::PlayOccupation {
            card_id: "D144".into(),
        });
        resumed
            .resolve_pending_and_resume(PendingResolution::RoundSpace { entry: 0, detail })
            .unwrap();
        assert_eq!(
            resumed.public.players[0].supply.food,
            before + 2 * u32::from(accept)
        );
        assert_eq!(
            resumed.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D144"),
            accept
        );
        assert_replay(&resumed);
    }
}
