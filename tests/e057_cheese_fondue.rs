//! E057 チーズフォンデュ (Cheese Fondue) regression tests.
//!
//! Contract: data/bga-card-tests/E057.json — each Bake Bread action that
//! converts at least 1 grain into bread grants +1 food while the owner keeps
//! at least 1 sheep and +1 food while the owner keeps at least 1 cattle, once
//! per bake action (not per grain and not per animal). The engine gate is the
//! same `after_bake_bread` site A030/C061 use; BGA bug #76854 rules that
//! converting 0 grain is not a Bake Bread action, and `Game::apply` rejects a
//! bake of 0 outright, so no separate zero-grain trigger test can exist here.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Improvement, Pasture, RoundCard, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn action(space: Space, detail: Detail) -> Action {
    Action { space, detail }
}

fn bake(grain: u32) -> Action {
    action(
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![],
            bake: grain,
        },
    )
}

/// Seat 0 has played E057, owns Fireplace2 and holds `grain` wheat; `pet` and
/// `pasture_animal` are the kept animals under test. The seed search reveals
/// Grain Utilization in round 1 and hands are filled with other cards, like
/// the sibling card tests.
fn setup(pet: Option<Animal>, pasture_animal: Option<Animal>, grain: u32) -> Game {
    let seed = (0..256)
        .find(|&seed| {
            Game::new(Config {
                seed,
                ..Config::default()
            })
            .public
            .revealed
            .first()
                == Some(&RoundCard::GrainUtilization)
        })
        .unwrap();
    let set = card_set_for_game(2, true);
    // E057 itself is injected into the played area below, so every seat is
    // dealt seven occupations and seven other minor improvements.
    let mut hands = vec![Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "E057");
        for hand in hands.iter_mut() {
            hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    // Card ownership and the animals under test are injected directly: the
    // Bake Bread action itself grants neither.
    let owner = &mut game.public.players[0];
    owner.played_cards.push("E057".into());
    owner.improvements.push(Improvement::Fireplace2);
    owner.pet = pet;
    if let Some(animal) = pasture_animal {
        owner.pastures.push(Pasture {
            id: 1,
            cells: vec![1],
            animal: Some(animal),
            quantity: 1,
        });
    }
    owner.supply.grain = grain;
    game
}

#[test]
fn e057_sheep_only_bake_grants_one_food() {
    let mut game = setup(Some(Animal::Sheep), None, 1);
    game.apply(bake(1)).unwrap();
    let p = &game.public.players[0];
    // Start player food (2) + fireplace conversion (1 grain -> 2 food) + 1.
    assert_eq!(p.supply.food, 5);
    assert_eq!(p.supply.grain, 0);
}

#[test]
fn e057_cattle_only_bake_grants_one_food() {
    let mut game = setup(None, Some(Animal::Cattle), 1);
    game.apply(bake(1)).unwrap();
    let p = &game.public.players[0];
    assert_eq!(p.supply.food, 5);
    assert_eq!(p.supply.grain, 0);
}

#[test]
fn e057_sheep_and_cattle_bake_grants_two_food_once_per_action() {
    let mut game = setup(Some(Animal::Sheep), Some(Animal::Cattle), 2);
    // Two qualifying E057 effects fire simultaneously, so the active player
    // chooses their resolution order (2016 Lookout p.8).
    let Transition::Paused(order) = game.apply_with_decisions(bake(2)).unwrap() else {
        panic!("two E057 tiers must pause with ChooseTriggerOrder");
    };
    let PendingKind::ChooseTriggerOrder { triggers, .. } = order.kind else {
        panic!("wrong decision kind");
    };
    assert_eq!(triggers.len(), 2);
    let saved = game.save_json().unwrap();
    for chosen_order in [vec![0, 1], vec![1, 0]] {
        let mut game = Game::load_json(&saved).unwrap();
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order })
                .unwrap(),
            Transition::Completed
        );
        let p = &game.public.players[0];
        // Food (2) + conversion (2 grain -> 4 food) + one +1 per animal tier,
        // regardless of the chosen order: once per action, not per grain.
        assert_eq!(p.supply.food, 8);
        assert_eq!(p.supply.grain, 0);
        let end = game.save_json().unwrap();
        assert_eq!(Game::load_json(&end).unwrap().save_json().unwrap(), end);
    }
}

#[test]
fn e057_bake_without_sheep_or_cattle_grants_nothing() {
    // A kept boar is not sheep and not cattle: both E057 tiers stay silent.
    let mut game = setup(Some(Animal::Boar), None, 1);
    game.apply(bake(1)).unwrap();
    let p = &game.public.players[0];
    assert_eq!(p.supply.food, 4);
    assert_eq!(p.supply.grain, 0);
    assert!(game.pending().is_none());
}

#[test]
fn e057_zero_grain_conversion_is_not_a_bake_action() {
    // Converting 0 grain is not a Bake Bread action (BGA bug #76854): the
    // engine rejects the action outright, so E057 can never observe it.
    let mut game = setup(Some(Animal::Sheep), Some(Animal::Cattle), 1);
    assert!(game.apply(bake(0)).is_err());
    let p = &game.public.players[0];
    assert_eq!(p.supply.food, 2);
    assert_eq!(p.supply.grain, 1);
    assert!(game.pending().is_none());
}
