//! E138 家畜の専門家 (Livestock Expert) scenario tests.
//!
//! Spec: `data/bga-card-specs/E138.json` (bga_checked; on_play; round_in 1..=11;
//! decision_owner owner; snapshot before_effect).
//! Contract: `data/bga-card-tests/E138.json`.
//! Source page: https://agricola.cloudfree.jp/?p=2615
//!
//! Effect summary (own words): Occupation with no cost, no prerequisite, and 0
//! printed points. When played in round 11 or earlier, choose one livestock
//! species and immediately gain as many animals of that species as the owner
//! already keeps on their farm.
//!
//! Coverage (including boundary conditions):
//! - Round 11 (inclusive upper bound): pauses on `PendingKind::ChooseAnimalDouble`
//!   and doubles the chosen livestock species.
//! - Round 12 (first round past the window): playable occupation, moves to
//!   `played_cards`, does not pause, and grants 0 animals.
//! - Zero animals on farm in round <= 11: playable occupation, does not pause,
//!   and grants 0 animals.
//! - Multi-species choice: offers only species with positive farm count in
//!   canonical order (Sheep, Boar, Cattle), grants the exact pre-effect count
//!   of the chosen species, and leaves unchosen species untouched.
//! - Rejects invalid resolution: choosing a species with 0 count or a mismatched
//!   `AnimalPlan` species fails cleanly without mutating game state or clearing
//!   the pending decision.
//! - Farm animal counting sources (Revised Edition Appendix p.5): counts
//!   animals across pastures, house pet, unfenced stables, and animal-holding
//!   cards (`card_animal_holdings`).
//! - Explicit `AnimalPlan` cooking / overflow discard: supports cooking excess
//!   gained animals with a Fireplace/Hearth or discarding overflow when pasture
//!   capacity is smaller than the gained amount.
//! - Animal acquisition bonus integration: doubling animals triggers
//!   `AfterAnimalAcquisitionBonusPoints` (e.g. A153 at >= 5 wild boar).
//! - Headless one-shot `Game::apply`: deterministically
//!   resolves via `default_resolution` without stalling, and event replay
//!   reproduces the final state hash.

use super::harness::Scenario;
use agricola_re_ai::card_animal_hold::{CardAnimalHolding, SlotCapacity, SlotKind};
use agricola_re_ai::cards::{CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Good, Improvement, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;

fn apply_interactive(s: &mut Scenario, space: Space, detail: Detail) -> Result<Transition, String> {
    s.apply_with_decisions(space, detail)
}

#[test]
fn e138_definition_and_registry_metadata() {
    let registry = build_default_registry().expect("default registry builds");
    let card = registry
        .get_by_external("E138")
        .expect("E138 registered in default registry");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
}

/// E138-round11-boundary: round 11 is inclusive ("round 11 or before").
#[test]
fn e138_round11_boundary_triggers_and_doubles_chosen_species() {
    let mut s = Scenario::new(2);
    s.set_round(11)
        .give_hand_card(0, "E138")
        // 2-cell pasture with 1 stable -> capacity 8, currently holding 3 sheep.
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 3)
        .set_stable(0, 2);

    let transition = apply_interactive(
        &mut s,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E138".to_string(),
        },
    )
    .expect("playing E138 in round 11 pauses for species choice");
    assert!(matches!(transition, Transition::Paused(_)));

    match &s.game.pending().expect("pending exists").kind {
        PendingKind::ChooseAnimalDouble {
            source_card,
            options,
        } => {
            assert_eq!(source_card, "E138");
            assert_eq!(options, &vec![(Animal::Sheep, 3)]);
        }
        other => panic!("expected ChooseAnimalDouble, got {other:?}"),
    }

    let resumed = s
        .resolve_pending(PendingResolution::ChooseAnimalDouble {
            animal: Animal::Sheep,
            animal_plan: None,
        })
        .expect("resolving E138 sheep doubling succeeds");
    assert_eq!(resumed, Transition::Completed);
    assert!(s.game.pending().is_none());
    assert!(s.player(0).played_cards.iter().any(|id| id == "E138"));
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 6);
    s.game.validate().expect("state valid after E138 round 11");
}

/// E138-round12-boundary: round 12 is outside the window; card still plays as
/// an occupation into `played_cards`, does not pause, and grants 0 animals.
#[test]
fn e138_round12_boundary_plays_without_effect() {
    let mut s = Scenario::new(2);
    s.set_round(12)
        .give_hand_card(0, "E138")
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 3)
        .set_stable(0, 2);

    let transition = apply_interactive(
        &mut s,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E138".to_string(),
        },
    )
    .expect("playing E138 in round 12 completes without pause");
    assert_eq!(transition, Transition::Completed);
    assert!(s.game.pending().is_none());
    assert!(s.player(0).played_cards.iter().any(|id| id == "E138"));
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 3);

    // Round 14 also grants nothing.
    let mut s14 = Scenario::new(2);
    s14.set_round(14).give_hand_card(0, "E138").add_pasture(
        0,
        0,
        vec![2, 3],
        Some(Animal::Cattle),
        2,
    );
    s14.play_occupation("E138")
        .expect("playing E138 in round 14 succeeds");
    assert_eq!(s14.player(0).animal_count(Animal::Cattle), 2);
}

/// E138-zero-animals: playing in round <= 11 with 0 animals on farm completes
/// immediately without creating an empty/unresolvable pending decision.
#[test]
fn e138_zero_animals_completes_without_pause() {
    let mut s = Scenario::new(2);
    s.set_round(4).give_hand_card(0, "E138");
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 0);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 0);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 0);

    let transition = apply_interactive(
        &mut s,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E138".to_string(),
        },
    )
    .expect("playing E138 with 0 animals succeeds without pause");
    assert_eq!(transition, Transition::Completed);
    assert!(s.game.pending().is_none());
    assert!(s.player(0).played_cards.iter().any(|id| id == "E138"));
}

/// E138-multi-species: when keeping multiple species, only kept species are
/// offered; choosing one doubles only that species and rejects unoffered ones.
#[test]
fn e138_multi_species_choice_and_validation() {
    let mut s = Scenario::new(2);
    s.set_round(8)
        .give_hand_card(0, "E138")
        // Pasture 0: capacity 4, 2 sheep.
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 2)
        // Pasture 1: capacity 8 (2 cells + stable), 3 cattle.
        .add_pasture(0, 1, vec![7, 8], Some(Animal::Cattle), 3)
        .set_stable(0, 7);
    // 0 boar on farm -> Boar must NOT be in options.

    let transition = apply_interactive(
        &mut s,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E138".to_string(),
        },
    )
    .expect("playing E138 pauses");
    assert!(matches!(transition, Transition::Paused(_)));

    match &s.game.pending().expect("pending").kind {
        PendingKind::ChooseAnimalDouble { options, .. } => {
            assert_eq!(options, &vec![(Animal::Sheep, 2), (Animal::Cattle, 3)]);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    // Choosing Boar (0 owned, not in options) must fail and preserve pending state.
    let snapshot_hash = s.game.state_hash();
    assert!(
        s.resolve_pending(PendingResolution::ChooseAnimalDouble {
            animal: Animal::Boar,
            animal_plan: None,
        })
        .is_err(),
        "unoffered species must be rejected"
    );
    assert!(s.game.pending().is_some());
    assert_eq!(s.game.state_hash(), snapshot_hash);

    // Mismatched AnimalPlan species must also fail atomically.
    assert!(
        s.resolve_pending(PendingResolution::ChooseAnimalDouble {
            animal: Animal::Cattle,
            animal_plan: Some(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![(0, 2)],
                to_stables: vec![],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        })
        .is_err(),
        "mismatched animal_plan species must be rejected"
    );
    assert!(s.game.pending().is_some());
    assert_eq!(s.game.state_hash(), snapshot_hash);

    // Choosing Cattle gains 3 cattle -> total 6 cattle, sheep stays 2.
    let resumed = s
        .resolve_pending(PendingResolution::ChooseAnimalDouble {
            animal: Animal::Cattle,
            animal_plan: None,
        })
        .expect("choosing cattle succeeds");
    assert_eq!(resumed, Transition::Completed);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 6);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 2);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 0);
}

/// E138-farm-sources: counts animals across pasture, house pet, unfenced stable,
/// and card-held animals (`card_animal_holdings`).
#[test]
fn e138_counts_pasture_pet_unfenced_stable_and_card_held_animals() {
    let mut s = Scenario::new(4);
    s.set_round(6)
        .give_hand_card(0, "E138")
        .place_played_card(0, "A086")
        // 2 boar in pasture 0 (capacity 8 with stable at 2).
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Boar), 2)
        .set_stable(0, 2)
        // Empty pasture 1 (capacity 4) to accommodate extra gained boars.
        .add_pasture(0, 1, vec![7, 8], None, 0)
        // Unfenced stable at cell 14 holding 1 boar.
        .set_stable(0, 14);
    s.game.public.players[0].farm[14].stable_animal = Some(Animal::Boar);
    // House pet holding 1 boar.
    s.game.public.players[0].pet = Some(Animal::Boar);
    // 1 boar held on a card animal-holding space.
    s.game.public.players[0]
        .card_animal_holdings
        .push(CardAnimalHolding {
            card_id: "A086".to_string(),
            kind: SlotKind::Specific(Animal::Boar),
            capacity: SlotCapacity::Fixed(2),
            animals: vec![Animal::Boar],
            stored_wood: 0,
            unused_food_yield: false,
        });

    // Pre-effect total = 2 (pasture) + 1 (unfenced stable) + 1 (pet) + 1 (card holding) = 5 boars.
    let transition = apply_interactive(
        &mut s,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E138".to_string(),
        },
    )
    .expect("playing E138 pauses");
    assert!(matches!(transition, Transition::Paused(_)));

    match &s.game.pending().expect("pending").kind {
        PendingKind::ChooseAnimalDouble { options, .. } => {
            assert_eq!(options, &vec![(Animal::Boar, 5)]);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    let resumed = s
        .resolve_pending(PendingResolution::ChooseAnimalDouble {
            animal: Animal::Boar,
            animal_plan: None,
        })
        .expect("doubling 5 boars succeeds");
    assert_eq!(resumed, Transition::Completed);
    // Pre-effect 5 boars + 5 gained (all fit in pasture 0, capacity 8) = 10;
    // `animal_count` includes the card-held boar.
    assert_eq!(s.player(0).animal_count(Animal::Boar), 10);
    assert_eq!(
        s.player(0)
            .card_animal_holdings
            .iter()
            .flat_map(|h| h.animals.iter())
            .filter(|a| **a == Animal::Boar)
            .count(),
        1
    );
}

/// E138-overflow-and-cook: when capacity cannot hold all gained animals,
/// default `auto_animal_plan` discards overflow, while an explicit `AnimalPlan`
/// can cook excess animals into food using a Fireplace.
#[test]
fn e138_capacity_overflow_discard_and_explicit_cooking_plan() {
    // Case A: no cooking improvement -> auto_animal_plan fills free capacity and discards overflow.
    let mut s = Scenario::new(2);
    s.set_round(5)
        .give_hand_card(0, "E138")
        // 1-cell pasture (capacity 2), already full with 2 sheep; pet slot is free (capacity 1).
        .add_pasture(0, 0, vec![2], Some(Animal::Sheep), 2);
    let transition = apply_interactive(
        &mut s,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E138".to_string(),
        },
    )
    .expect("pauses");
    assert!(matches!(transition, Transition::Paused(_)));
    s.resolve_pending(PendingResolution::ChooseAnimalDouble {
        animal: Animal::Sheep,
        animal_plan: None,
    })
    .expect("resolves with 1 to pet and 1 discarded");
    // 2 in pasture + 1 pet = 3 sheep (1 overflow discarded).
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 3);
    assert_eq!(s.player(0).pet, Some(Animal::Sheep));

    // Case B: with Fireplace2, explicit AnimalPlan cooks the 1 overflow sheep for 2 food.
    let mut s2 = Scenario::new(2);
    s2.set_round(5)
        .give_hand_card(0, "E138")
        .add_major(0, Improvement::Fireplace2)
        .add_pasture(0, 0, vec![2], Some(Animal::Sheep), 2);
    let food_before = s2.good(0, Good::Food);

    let transition = apply_interactive(
        &mut s2,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E138".to_string(),
        },
    )
    .expect("pauses");
    assert!(matches!(transition, Transition::Paused(_)));
    s2.resolve_pending(PendingResolution::ChooseAnimalDouble {
        animal: Animal::Sheep,
        animal_plan: Some(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 1,
            discard: 0,
            to_cards: vec![],
        }),
    })
    .expect("explicit cooking plan succeeds");
    assert_eq!(s2.player(0).animal_count(Animal::Sheep), 3);
    assert_eq!(s2.good(0, Good::Food), food_before + 2);
}

/// E138-acquisition-bonus: gaining animals via E138 triggers
/// `AfterAnimalAcquisitionBonusPoints` (A153: 3 bonus points at >= 5 boar).
#[test]
fn e138_triggers_animal_acquisition_bonus_points() {
    let mut s = Scenario::new(4);
    s.set_round(7)
        .set_good(0, Good::Food, 5)
        .place_played_card(0, "A153")
        .give_hand_card(0, "E138")
        // 3 boars in a 2-cell pasture with 1 stable (capacity 8).
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Boar), 3)
        .set_stable(0, 2);
    assert_eq!(s.player(0).animal_acquisition_bonus_points, 0);

    let transition = apply_interactive(
        &mut s,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E138".to_string(),
        },
    )
    .expect("playing E138 as 2nd occupation pays 1 food and pauses");
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(s.good(0, Good::Food), 4);

    s.resolve_pending(PendingResolution::ChooseAnimalDouble {
        animal: Animal::Boar,
        animal_plan: None,
    })
    .expect("doubling 3 boars to 6 fires A153");
    assert_eq!(s.player(0).animal_count(Animal::Boar), 6);
    assert_eq!(s.player(0).animal_acquisition_bonus_points, 3);
}

/// E138-headless-and-replay: one-shot `Game::apply` and
/// `Game::save_json` / `Game::load_json` replay both handle E138 cleanly.
#[test]
fn e138_headless_apply_and_replay_roundtrip() {
    // 1. One-shot headless `Game::apply` uses `default_resolution`
    //    (2 cattle * 6 = 12 > 2 sheep * 4 = 8 -> chooses Cattle).
    let mut s = Scenario::new(2);
    s.set_round(3)
        .give_hand_card(0, "E138")
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 2)
        .add_pasture(0, 1, vec![7, 8], Some(Animal::Cattle), 2)
        .set_stable(0, 7);
    s.play_occupation("E138")
        .expect("one-shot Game::apply resolves E138 via default_resolution");
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 4);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 2);

    // 2. Full legal multi-turn game from round 1: SheepMarket -> Lessons(E138) ->
    //    save_json -> load_json replay verification.
    let set = agricola_re_ai::cards::card_set_for_game(2, true);
    let mut base = agricola_re_ai::model::Game::with_cards(
        agricola_re_ai::model::Config {
            players: 2,
            seed: 77,
            additional_action_space_enabled: false,
        },
        set.clone(),
    )
    .expect("game setup");
    let starter = base.public.start_player;
    let mut hands = base.cards.hands.clone();
    // Ensure E138 is in `starter`'s 7-card hand while preserving exact hand sizes.
    if !hands[starter].iter().any(|id| id == "E138") {
        let displaced = hands[starter][0].clone();
        if let Some(other_hand) = hands.iter_mut().find(|h| h.iter().any(|id| id == "E138")) {
            let pos = other_hand.iter().position(|id| id == "E138").unwrap();
            other_hand[pos] = displaced;
        }
        hands[starter][0] = "E138".to_string();
    }
    base = agricola_re_ai::model::Game::with_cards_and_hands_with_start_player(
        base.config.clone(),
        set,
        hands,
        starter,
    )
    .expect("game with explicit hands");

    // Advance until RoundCard::SheepMarket is revealed (Stage 1: rounds 1..=4).
    while !base
        .public
        .revealed
        .contains(&agricola_re_ai::model::RoundCard::SheepMarket)
    {
        let fallback = [
            Space::DayLaborer,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Fishing,
            Space::Hollow,
            Space::Copse,
        ];
        let sp = fallback
            .into_iter()
            .find(|s| base.available_spaces().contains(s))
            .expect("available fallback space");
        base.apply(Action {
            space: sp,
            detail: Detail::None,
        })
        .expect("fallback step");
    }

    // Wait until `starter` is active, then take SheepMarket (keep 1 in Pet, discard rest).
    while base.public.active_player != starter {
        let sp = [
            Space::DayLaborer,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
        ]
        .into_iter()
        .find(|s| base.available_spaces().contains(s))
        .expect("other player space");
        base.apply(Action {
            space: sp,
            detail: Detail::None,
        })
        .expect("other player step");
    }
    let market_sheep = base
        .public
        .animal_accumulations
        .get(&Space::SheepMarket)
        .copied()
        .unwrap_or(1);
    base.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: market_sheep.saturating_sub(1),
            to_cards: vec![],
        }),
    })
    .expect("starter takes 1 sheep into pet");
    assert_eq!(base.public.players[starter].animal_count(Animal::Sheep), 1);

    // Advance to `starter`'s next turn while Lessons is available.
    while base.public.active_player != starter || !base.available_spaces().contains(&Space::Lessons)
    {
        let sp = [
            Space::DayLaborer,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Fishing,
        ]
        .into_iter()
        .find(|s| base.available_spaces().contains(s))
        .expect("available space");
        base.apply(Action {
            space: sp,
            detail: Detail::None,
        })
        .expect("advance to starter turn with Lessons free");
    }

    let paused = base
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E138".to_string(),
            },
        })
        .expect("Lessons E138 pauses");
    assert!(matches!(paused, Transition::Paused(_)));

    // Save/load while paused must verify cleanly.
    let paused_json = base.save_json().expect("paused save_json");
    let paused_loaded =
        agricola_re_ai::model::Game::load_json(&paused_json).expect("paused load_json");
    assert_eq!(paused_loaded.state_hash(), base.state_hash());

    // Resolve pending decision and verify save/load full event-log replay!
    let completed = base
        .resolve_pending_and_resume(PendingResolution::ChooseAnimalDouble {
            animal: Animal::Sheep,
            animal_plan: None,
        })
        .expect("resolve E138");
    assert_eq!(completed, Transition::Completed);
    let final_json = base.save_json().expect("final save_json");
    let final_loaded =
        agricola_re_ai::model::Game::load_json(&final_json).expect("final load_json");
    assert_eq!(final_loaded.state_hash(), base.state_hash());

    // 3. One-shot headless `Game::apply` with a single kept species also
    //    resolves deterministically via `default_resolution`.
    let mut s_ai = Scenario::new(2);
    s_ai.set_round(3).give_hand_card(0, "E138").add_pasture(
        0,
        0,
        vec![2, 3],
        Some(Animal::Boar),
        2,
    );
    s_ai.play_occupation("E138")
        .expect("one-shot Game::apply resolves E138 cleanly");
    assert_eq!(s_ai.player(0).animal_count(Animal::Boar), 4);
}
