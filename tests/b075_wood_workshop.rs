//! The mandatory wood is visible to affordability, paid exactly once, and
//! is not available until after the Workshop itself is in the played area.
#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail, PurchaseMode};
use agricola_re_ai::model::{Config, Game, Good, Improvement, Space};
use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};
use harness::Scenario;

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn minor(card: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card.into(),
        },
    }
}

fn purchase(improvement: Improvement, mode: PurchaseMode) -> Detail {
    Detail::BuyWithMode {
        improvement,
        instant_baking: vec![],
        mode,
    }
}

#[test]
fn b075_real_workshop_bridges_the_cost_of_a_later_minor() {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["B075".into(), "B062".into(), "A085".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut rest = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !["B075", "B062", "A085"].contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 {
                if kind == CardKind::MinorImprovement {
                    5
                } else {
                    6
                }
            } else {
                7
            };
            hand.extend(rest.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let initial = g.save_json().unwrap();
    assert!(!g
        .detail_hints(Space::MeetingPlace)
        .minors
        .iter()
        .any(|id| id == "B075"));
    assert!(g.apply(minor("B075")).is_err());
    assert_eq!(g.save_json().unwrap(), initial);
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A085".into(),
        },
    })
    .unwrap();
    g.apply(work(Space::Fishing)).unwrap();
    g.apply(work(Space::ClayPit)).unwrap();
    g.apply(work(Space::ReedBank)).unwrap();
    assert!(g
        .detail_hints(Space::MeetingPlace)
        .minors
        .iter()
        .any(|id| id == "B075"));
    assert!(!g
        .detail_hints(Space::MeetingPlace)
        .minors
        .iter()
        .any(|id| id == "B062"));
    g.apply(minor("B075")).unwrap();
    assert_eq!(
        g.public.players[0].supply.wood, 0,
        "Workshop must not credit itself"
    );
    g.apply(work(Space::Fishing)).unwrap();
    g.apply(work(Space::ClayPit)).unwrap();
    g.apply(work(Space::ReedBank)).unwrap();
    assert!(g
        .detail_hints(Space::MeetingPlace)
        .minors
        .iter()
        .any(|id| id == "B062"));
    assert_eq!(g.public.players[0].supply.wood, 0);
    g.apply(minor("B062")).unwrap();
    assert_eq!(
        g.public.players[0].supply.wood, 0,
        "the one earned wood paid the minor"
    );
    assert_eq!(g.public.players[1].supply.wood, 0);
    let saved = g.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
}

#[test]
fn b075_major_affordability_is_shared_with_cpu_and_commit() {
    for owner in [false, true] {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .reveal_round_card(agricola_re_ai::model::RoundCard::MajorImprovement)
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Stone, 3);
        if owner {
            s.place_played_card(0, "B075");
        }
        let snapshot = s.game.save_json().unwrap();
        let action = purchase(Improvement::Well, PurchaseMode::Pay);
        assert_eq!(
            s.game
                .detail_hints(Space::MajorImprovement)
                .improvements
                .contains(&Improvement::Well),
            owner
        );
        let choice =
            SimpleDetails.produce(&s.game.observation(0).unwrap(), Space::MajorImprovement);
        assert_eq!(
            matches!(
                choice.map(|action| action.detail),
                Some(Detail::Buy {
                    improvement: Improvement::Well,
                    ..
                })
            ),
            owner
        );
        assert_eq!(s.apply(Space::MajorImprovement, action).is_ok(), owner);
        if owner {
            assert_eq!(s.good(0, Good::Wood), 0);
            assert_eq!(s.good(0, Good::Stone), 0);
        } else {
            assert_eq!(s.game.save_json().unwrap(), snapshot);
        }
    }
}

#[test]
fn b075_exchange_builds_but_unaffordable_major_does_not_grant_wood() {
    let mut s = Scenario::new(2);
    s.set_round(4)
        .reveal_round_card(agricola_re_ai::model::RoundCard::MajorImprovement)
        .place_played_card(0, "B075")
        .add_major(0, Improvement::Fireplace2)
        .give_hand_card(0, "B062")
        .set_good(0, Good::Wood, 0);
    let before = s.game.save_json().unwrap();
    assert!(s
        .apply(
            Space::MajorImprovement,
            purchase(Improvement::Joinery, PurchaseMode::Pay)
        )
        .is_err());
    assert_eq!(s.game.save_json().unwrap(), before);
    s.must_apply(
        Space::MajorImprovement,
        purchase(
            Improvement::Hearth4,
            PurchaseMode::Exchange(Improvement::Fireplace2),
        ),
    );
    assert_eq!(s.good(0, Good::Wood), 1);
    assert!(!s.player(0).improvements.contains(&Improvement::Fireplace2));
    assert!(s.player(0).improvements.contains(&Improvement::Hearth4));
}

#[test]
fn b075_registration_is_experimental_only() {
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("B075")
        .is_none());
    for n in 2..=4 {
        assert!(card_set_for_game(n, true).definition("B075").is_some());
        assert!(card_set_for_game(n, false).definition("B075").is_none());
    }
}

#[test]
fn b075_credit_is_visible_in_optional_major_offers_but_not_paid_twice() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

    for quarry in [false, true] {
        let mut s = Scenario::new(2);
        s.set_round(5)
            .place_played_card(0, "B075")
            .set_good(0, Good::Wood, 0)
            .set_good(0, Good::Stone, 3);
        s.game.public.improvement_market = vec![Improvement::Well];
        let action = if quarry {
            s.reveal_round_card(agricola_re_ai::model::RoundCard::WesternQuarry)
                .place_played_card(0, "A023");
            (Space::WesternQuarry, Detail::None)
        } else {
            s.give_hand_card(0, "D095");
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D095".into(),
                },
            )
        };
        let Transition::Paused(offer) = s.apply_with_decisions(action.0, action.1).unwrap() else {
            panic!("projected wood should make the Well offer payable");
        };
        assert_eq!(s.good(0, Good::Wood), 0);
        let answer = match offer.kind {
            PendingKind::SiteManagerPurchase { options } => {
                let option_index = options
                    .iter()
                    .position(|offer| {
                        offer.improvement == Improvement::Well && offer.plan.is_empty()
                    })
                    .unwrap();
                PendingResolution::SiteManagerPurchase {
                    option_index,
                    baking: vec![],
                }
            }
            PendingKind::ImprovementAction {
                available_improvements,
                ..
            } => {
                assert!(available_improvements
                    .iter()
                    .any(|item| item.improvement_id == "Well"));
                PendingResolution::ImprovementAction {
                    improvement_index: 0,
                }
            }
            other => panic!("unexpected offer: {other:?}"),
        };
        assert!(matches!(
            s.resolve_pending(answer).unwrap(),
            Transition::Completed
        ));
        assert!(s.player(0).improvements.contains(&Improvement::Well));
        assert_eq!(s.good(0, Good::Wood), 0);
    }
}

#[test]
fn b075_grants_wood_for_a_distinct_free_piggy_bank_build() {
    let mut s = Scenario::new(2);
    s.set_round(4)
        .reveal_round_card(agricola_re_ai::model::RoundCard::MajorImprovement)
        .place_played_card(0, "B075")
        .place_played_card(0, "E027")
        .set_good(0, Good::Wood, 0)
        .set_good(0, Good::Clay, 3)
        .set_good(0, Good::Stone, 1);
    s.game
        .public
        .card_accumulations
        .entry(0)
        .or_default()
        .entry("E027".into())
        .or_default()
        .insert(Good::Food, 6);
    s.must_apply(
        Space::MajorImprovement,
        purchase(Improvement::ClayOven, PurchaseMode::Pay),
    );
    assert!(s.player(0).improvements.contains(&Improvement::ClayOven));
    assert!(s.player(0).improvements.contains(&Improvement::Fireplace2));
    assert_eq!(s.good(0, Good::Wood), 2, "one for each completed build");
}
