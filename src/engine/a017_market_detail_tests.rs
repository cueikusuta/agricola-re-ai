//! Actual setup and placements: seed 2 opens a one-sheep market in round 3.
use super::*;
use crate::cards::{card_definition, verified_basic_card_set, CardKind};
use crate::pending::{PendingKind, PendingResolution};

fn ready() -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    if set.definition("A017").is_none() {
        set.definitions.push(card_definition("A017").unwrap());
    }
    let ids = |kind| {
        set.definitions
            .iter()
            .filter(move |c| c.kind == kind && c.id != "A017")
            .map(|c| c.id.clone())
    };
    let mut occ = ids(CardKind::Occupation);
    let mut minor = std::iter::once("A017".to_owned()).chain(ids(CardKind::MinorImprovement));
    let hands = (0..2)
        .map(|_| occ.by_ref().take(7).chain(minor.by_ref().take(7)).collect())
        .collect();
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 2,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    use Space::*;
    for space in [
        Forest,
        GrainSeeds,
        MeetingPlace,
        Fishing,
        Forest,
        GrainSeeds,
        DayLaborer,
        Fishing,
    ] {
        let detail = if space == MeetingPlace {
            Detail::PlayMinor {
                card_id: "A017".into(),
            }
        } else {
            Detail::None
        };
        g.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(g.public.active_player, 0);
    assert_eq!(g.public.animal_accumulations.get(&SheepMarket), Some(&1));
    g
}

fn sheep() -> Action {
    let mut plan = AnimalPlan::discard_all(Animal::Sheep, 0);
    plan.pet = true;
    Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(plan),
    }
}

fn wrapped(a: Action) -> Action {
    Action {
        space: a.space,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(a.detail),
            plan: Default::default(),
        },
    }
}

#[test]
fn empty_payment_and_direct_animal_placement_share_pending_and_log() {
    let g = ready();
    let mut a = g.clone();
    let mut b = g.clone();
    let plain = a.apply_with_decisions(sheep()).unwrap();
    let boxed = b.apply_with_decisions(wrapped(sheep())).unwrap();
    assert_eq!(plain, boxed);
    let Transition::Paused(pending) = plain else {
        panic!("missing plow choice")
    };
    assert!(matches!(
        pending.kind,
        PendingKind::PlowFields { ref source_card, amount: 1, .. } if source_card == "A017"
    ));
    let paused = b.save_json().unwrap();
    assert_eq!(a.save_json().unwrap(), paused);
    assert!(b
        .resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![usize::MAX],
        })
        .is_err());
    assert_eq!(b.save_json().unwrap(), paused);
    for (site_indices, fields) in [(vec![0], 1), (vec![], 0)] {
        let mut resumed = Game::load_json(&paused).unwrap();
        assert_eq!(
            resumed
                .resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(resumed.public.players[0].fields(), fields);
        assert_eq!(resumed.public.card_uses_game.get("A017"), Some(&1));
        let saved = resumed.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    }
}

fn assert_legacy_replay(mut legacy: Game) {
    // The pre-fix writer ran the same transaction with the original wrapper.
    legacy
        .apply_with_plans_impl(wrapped(sheep()), None, None, &SimpleHarvestDetails, false)
        .unwrap();
    let old = legacy.save_json().unwrap();
    let restored = Game::load_json(&old).unwrap();
    assert_eq!(restored.public.players[0].fields(), 0);
    assert!(!restored.public.card_uses_game.contains_key("A017"));
    assert_eq!(restored.save_json().unwrap(), old);
}

#[test]
fn new_one_shot_plows_but_v5_wrapped_work_replays_as_recorded() {
    let mut g = ready();
    assert_legacy_replay(g.clone());
    g.apply(wrapped(sheep())).unwrap();
    assert_eq!(g.public.players[0].fields(), 1);
}

#[test]
fn invalid_payment_nested_or_wrong_space_still_fail_atomically() {
    let mut g = ready();
    let before = g.save_json().unwrap();
    let mut paid = wrapped(sheep());
    if let Detail::WithCostSubstitution { plan, .. } = &mut paid.detail {
        *plan = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
            material_from: Good::Wood,
            material_to: Good::Clay,
            amount: 1,
        }]);
    }
    let wrong = Action {
        space: Space::Farmland,
        ..wrapped(sheep())
    };
    for action in [paid, wrapped(wrapped(sheep())), wrong] {
        assert!(g.validate_action(&action).is_err());
        assert!(g.apply_with_decisions(action).is_err());
        assert_eq!(g.save_json().unwrap(), before);
    }
}

#[test]
fn last_worker_harvest_previews_the_same_plow_without_committing() {
    use Space::*;
    let mut g = ready();
    for space in [Forest, MeetingPlace, ClayPit] {
        g.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    g.apply(Action {
        space: SheepMarket,
        detail: Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, 1)),
    })
    .unwrap();
    for space in [Forest, ClayPit, ReedBank] {
        g.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(g.public.active_player, 0);
    assert!(g.will_harvest_after_work());
    assert_legacy_replay(g.clone());
    let before = g.save_json().unwrap();
    let plain = g.preview_harvest(&sheep(), None).unwrap();
    let boxed = g.preview_harvest(&wrapped(sheep()), None).unwrap();
    assert_eq!(boxed, plain);
    assert_eq!(boxed.players[0].fields(), 1);
    assert_eq!(g.save_json().unwrap(), before);
    g.apply(wrapped(sheep())).unwrap();
    assert_eq!(g.public.players[0].fields(), 1);
    Game::load_json(&g.save_json().unwrap()).unwrap();
}

#[test]
fn a017_real_saved_game_use_must_match_logged_replay() {
    // ready() deals the canonical definition in the test set, then plays
    // eight genuine logged placements to reach the one-sheep market.
    let mut game = ready();
    let Transition::Paused(offer) = game.apply_with_decisions(sheep()).unwrap() else {
        panic!("A017 must offer the extra field");
    };
    assert!(matches!(
        offer.kind,
        PendingKind::PlowFields {
            ref source_card,
            amount: 1,
            once_per_game: true,
            ..
        } if source_card == "A017"
    ));
    for (site_indices, fields) in [(vec![0], 1), (vec![], 0)] {
        let mut resolved = game.clone();
        assert_eq!(
            resolved
                .resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(resolved.public.players[0].fields(), fields);
        assert_eq!(resolved.public.players[0].animal_count(Animal::Sheep), 1);
        assert_eq!(resolved.public.card_uses_game.get("A017"), Some(&1));
        assert_eq!(
            Game::load_json(&resolved.save_json().unwrap())
                .unwrap()
                .public,
            resolved.public
        );

        let mut forged = resolved.clone();
        assert_eq!(forged.public.card_uses_game.remove("A017"), Some(1));
        assert_eq!(forged.state_hash(), resolved.state_hash());
        assert_ne!(forged.integrity_hash(), resolved.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved A017 game use"), "{error}");
    }
}
