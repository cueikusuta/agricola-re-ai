//! B167 厩舎長 (Stable Sergeant) scenario tests.
//!
//! Spec: `data/bga-card-specs/B167.json` (implementation_status `implemented`).
//! Contract: `data/bga-card-tests/B167.json` (B167-normal / B167-not-triggered).
//! Source page: https://agricola.cloudfree.jp/?p=3090
//!
//! Effect summary (own words): 4-player occupation, no cost, 0 printed points.
//! When played the owner MAY pay 2 food to gain 1 sheep + 1 wild boar + 1
//! cattle, but only if all three animals can be kept on the farm at the same
//! time (all-or-nothing; per-species homes, not a total slot count).
//!
//! Coverage (including boundary conditions):
//! - Definition/registry metadata and the 4-player-only gate (absent from the
//!   2p/3p pools; unplayable at 3p).
//! - Optional accept: pays exactly 2 food, gains exactly 1/1/1, placements land
//!   in the sheep pasture / empty unfenced stable / pet slot; state validates
//!   and the resolved save round-trips.
//! - Optional decline: nothing changes (payment and animals untouched) and the
//!   card still ends up in `played_cards`.
//! - Not-triggered: no offer when the owner cannot pay (< 2 food) or when the
//!   three animals cannot all be housed at once — no pending, no gains.
//! - Headless one-shot `Game::apply` auto-declines through
//!   `PendingKind::default_resolution`; its save is byte-identical to the
//!   interactively declined save (the B166 idiom).
//! - Auto placement only uses pastures / empty unfenced stables / pet: an
//!   on-card animal slot (A086) never rescues an otherwise unhouseable
//!   bundle, while an explicit `AnimalPlan` may use it (boundary pair).
//! - Explicit plans that would cook or discard any of the gained animals, or
//!   that mismatch species/count, are rejected before any mutation (state
//!   byte-identical, pending decision survives).
//! - Animal-acquisition bonuses fire on accept (A153: 3 points at >= 5 boar).
//! - Save/load round-trips both while paused and after resolution.

use super::harness::Scenario;
use agricola_re_ai::card_animal_hold::{CardAnimalHolding, SlotCapacity, SlotKind};
use agricola_re_ai::cards::{
    card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::Game;
use serde_json::json;

/// A 4-player board where the automatic bundle fits: one sheep pasture
/// (2 cells, capacity 4, currently holding 1 sheep), one empty unfenced
/// stable at cell 5 and the free pet slot, so sheep -> pasture, boar ->
/// stable, cattle -> pet. 6 food covers the bundle with room to observe the
/// occupation fee (free as the first occupation).
fn stable_sergeant_base() -> Scenario {
    let mut s = Scenario::new(4);
    s.set_round(5)
        .set_good(0, Good::Food, 6)
        .give_hand_card(0, "B167")
        .set_rooms(0, 2)
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 1)
        .set_stable(0, 5);
    s
}

fn play_b167() -> Detail {
    Detail::PlayOccupation {
        card_id: "B167".to_string(),
    }
}

fn assert_b167_bundle(kind: &PendingKind) {
    let PendingKind::Custom {
        source_card,
        payload,
    } = kind
    else {
        panic!("expected a Custom bundle decision, got {kind:?}");
    };
    assert_eq!(source_card, "B167");
    assert_eq!(
        payload["type"],
        "on_play_optional_pay_food_for_three_animals"
    );
    assert_eq!(payload["food_cost"], 2);
    assert_eq!(
        payload["gains"],
        json!([["sheep", 1], ["boar", 1], ["cattle", 1]])
    );
}

/// B167 definition metadata plus the 4-player-only pool gate: the card is
/// registered with its printed prerequisite, never enters 2p/3p pools, and a
/// 3p play attempt fails cleanly.
#[test]
fn b167_definition_and_four_player_gate() {
    let registry = build_default_registry().expect("default registry builds");
    let card = registry
        .get_by_external("B167")
        .expect("B167 registered in default registry");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.effects.iter().any(|effect| {
        matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )
    }));

    assert!(card_set_for_game(2, true).definition("B167").is_none());
    assert!(card_set_for_game(3, true).definition("B167").is_none());
    assert!(card_set_for_game(4, true).definition("B167").is_some());

    // At 3 players the definition is absent from the card set, so the play
    // itself fails before any state changes.
    let mut s = Scenario::new(3);
    s.give_hand_card(0, "B167");
    assert!(s.play_occupation("B167").is_err());
    assert!(s.game.pending().is_none());
}

/// B167-accept: the offer pauses with the printed bundle payload, paying
/// 2 food gains exactly 1 sheep + 1 boar + 1 cattle into their automatic
/// homes, and the resolved state validates and round-trips through
/// save/load.
#[test]
fn b167_optional_bundle_accept_pays_two_food_and_gains_three_animals() {
    let mut s = stable_sergeant_base();
    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("playing B167 with housing and food pauses for the bundle");
    assert!(matches!(transition, Transition::Paused(_)));
    assert_b167_bundle(&s.game.pending().expect("bundle pending").kind);
    assert!(s.player(0).played_cards.iter().any(|id| id == "B167"));

    let food_at_pause = s.good(0, Good::Food);
    let resumed = s
        .resolve_pending(PendingResolution::Custom {
            payload: json!({
                "type": "on_play_optional_pay_food_for_three_animals",
                "confirmed": true,
            }),
        })
        .expect("accepting the bundle succeeds");
    assert_eq!(resumed, Transition::Completed);
    assert!(s.game.pending().is_none());

    // Exactly the printed exchange: -2 food, +1/+1/+1 animals.
    assert_eq!(s.good(0, Good::Food), food_at_pause - 2);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 2);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 1);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 1);
    // Automatic homes: sheep into pasture 0, boar into the unfenced stable,
    // cattle into the pet slot.
    let p0 = s.player(0);
    assert_eq!(p0.pastures[0].animal, Some(Animal::Sheep));
    assert_eq!(p0.pastures[0].quantity, 2);
    assert_eq!(p0.farm[5].stable_animal, Some(Animal::Boar));
    assert_eq!(p0.pet, Some(Animal::Cattle));
    s.game.validate().expect("state valid after accepting B167");

    let saved = s.game.save_json().expect("save_json after accept");
    let reloaded: Game = serde_json::from_str(&saved).expect("serde round-trip after accept");
    reloaded.validate().expect("reloaded state valid");
    assert_eq!(reloaded.save_json().unwrap(), saved);
}

/// B167-decline: answering the same decision with `confirmed: false` keeps
/// the payment and every animal untouched; the card itself stays played.
#[test]
fn b167_owner_can_decline_without_any_change() {
    let mut s = stable_sergeant_base();
    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("playing B167 pauses");
    assert!(matches!(transition, Transition::Paused(_)));
    let food_at_pause = s.good(0, Good::Food);

    let resumed = s
        .resolve_pending(PendingResolution::Custom {
            payload: json!({"confirmed": false}),
        })
        .expect("declining the bundle succeeds");
    assert_eq!(resumed, Transition::Completed);
    assert!(s.game.pending().is_none());

    assert_eq!(s.good(0, Good::Food), food_at_pause);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 0);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 0);
    assert_eq!(s.player(0).pastures[0].quantity, 1);
    assert!(s.player(0).farm[5].stable_animal.is_none());
    assert!(s.player(0).pet.is_none());
    assert!(s.player(0).played_cards.iter().any(|id| id == "B167"));
    s.game.validate().expect("state valid after declining B167");
}

/// B167-not-triggered: the printed offer does not exist when the owner
/// cannot pay 2 food, or when the three animals could not all be kept at
/// once (no pasture, no stable, pet already occupied). Both play straight
/// through with no pending decision and no gains — the spec's
/// `B167-not-triggered` contract.
#[test]
fn b167_skips_offer_without_food_or_housing() {
    // (i) Unpayable: 1 food < the printed 2 food.
    let mut s = stable_sergeant_base();
    s.set_good(0, Good::Food, 1);
    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("unpayable B167 still plays as a plain occupation");
    assert_eq!(transition, Transition::Completed);
    assert!(s.game.pending().is_none());
    assert_eq!(s.good(0, Good::Food), 1);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 0);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 0);
    assert!(s.player(0).played_cards.iter().any(|id| id == "B167"));

    // (ii) Unhouseable: no pasture, no stable, pet occupied — even with
    // enough food the bundle cannot be kept all-or-nothing, so no offer.
    let mut s = Scenario::new(4);
    s.set_round(5)
        .set_good(0, Good::Food, 6)
        .give_hand_card(0, "B167");
    s.game.public.players[0].pet = Some(Animal::Sheep);
    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("unhouseable B167 still plays as a plain occupation");
    assert_eq!(transition, Transition::Completed);
    assert!(s.game.pending().is_none());
    assert_eq!(s.good(0, Good::Food), 6);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 0);
    s.game
        .validate()
        .expect("state valid after the untriggered play");
}

/// B167-headless-and-replay: the one-shot `Game::apply` path auto-declines
/// through `PendingKind::default_resolution` (never stalling), its save is
/// byte-identical to the interactively declined save, and both the paused
/// and resolved saves round-trip through `save_json` / `load_json`.
#[test]
fn b167_headless_apply_auto_declines_and_replays() {
    let mut s = stable_sergeant_base();
    let original = s.game.clone();

    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("interactive B167 pauses");
    assert!(matches!(transition, Transition::Paused(_)));
    let before = s.game.save_json().expect("paused save_json");
    // The paused save itself round-trips before anything is answered.
    let reloaded_before: Game =
        serde_json::from_str(&before).expect("serde round-trip paused save");
    reloaded_before.validate().expect("reloaded paused valid");
    assert_eq!(reloaded_before.save_json().unwrap(), before);

    let mut declined = reloaded_before;
    declined
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"confirmed": false}),
        })
        .expect("decline from the reloaded pause");
    assert!(declined.pending().is_none());

    let mut headless = original;
    headless
        .apply(Action {
            space: Space::Lessons,
            detail: play_b167(),
        })
        .expect("headless B167 applies without stalling");
    assert!(headless.pending().is_none());
    assert!(headless.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B167"));
    assert_eq!(headless.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(headless.public.players[0].animal_count(Animal::Boar), 0);
    assert_eq!(headless.public.players[0].animal_count(Animal::Cattle), 0);
    assert_eq!(
        declined.save_json().expect("declined save_json"),
        headless.save_json().expect("headless save_json")
    );

    let saved = headless.save_json().expect("headless save_json");
    let reloaded_saved: Game = serde_json::from_str(&saved).expect("serde round-trip headless");
    reloaded_saved.validate().expect("reloaded headless valid");
    assert_eq!(reloaded_saved.save_json().unwrap(), saved);
}

/// B167-pasture-reuse: the gained sheep joins the owner's existing sheep
/// pasture (same id, quantity 1 -> 2) instead of needing a new one.
#[test]
fn b167_accept_reuses_the_existing_sheep_pasture() {
    let mut s = stable_sergeant_base();
    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("playing B167 pauses");
    assert!(matches!(transition, Transition::Paused(_)));

    s.resolve_pending(PendingResolution::Custom {
        payload: json!({"confirmed": true}),
    })
    .expect("accept succeeds");

    let p0 = s.player(0);
    assert_eq!(p0.pastures.len(), 1);
    assert_eq!(p0.pastures[0].id, 0);
    assert_eq!(p0.pastures[0].animal, Some(Animal::Sheep));
    assert_eq!(p0.pastures[0].quantity, 2);
    assert_eq!(p0.animal_count(Animal::Sheep), 2);
    assert_eq!(p0.animal_count(Animal::Boar), 1);
    assert_eq!(p0.animal_count(Animal::Cattle), 1);
    s.game.validate().expect("state valid after pasture reuse");
}

/// B167-on-card-boundary pair: automatic placement never uses on-card
/// animal slots, so a free A086 slot does not rescue an otherwise
/// unhouseable bundle (no offer). An explicit `AnimalPlan` MAY route the
/// boar onto A086, and the holding then carries it.
#[test]
fn b167_auto_ignores_on_card_slots_but_explicit_plans_may_use_them() {
    // Case A: no pasture, no stable, pet occupied — the only free home for
    // any animal is A086's mixed per-room slot, which auto placement ignores.
    let mut s = Scenario::new(4);
    s.set_round(5)
        .set_good(0, Good::Food, 6)
        .place_played_card(0, "A086")
        .give_hand_card(0, "B167");
    s.game.public.players[0].pet = Some(Animal::Sheep);
    s.game.public.players[0]
        .card_animal_holdings
        .push(CardAnimalHolding {
            card_id: "A086".to_string(),
            kind: SlotKind::Mixed,
            capacity: SlotCapacity::PerRoom,
            animals: vec![],
            stored_wood: 0,
            unused_food_yield: false,
        });
    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("auto-infeasible B167 still plays");
    assert_eq!(transition, Transition::Completed);
    assert!(s.game.pending().is_none());
    assert_eq!(s.player(0).animal_count(Animal::Boar), 0);
    assert!(s.player(0).card_animal_holdings[0].animals.is_empty());

    // Case B: with a real pasture + stable + pet the automatic bundle fits,
    // so the offer exists — and an explicit plan may spend it onto A086's
    // slot instead of the stable.
    let mut s = stable_sergeant_base();
    s.place_played_card(0, "A086");
    s.game.public.players[0]
        .card_animal_holdings
        .push(CardAnimalHolding {
            card_id: "A086".to_string(),
            kind: SlotKind::Mixed,
            capacity: SlotCapacity::PerRoom,
            animals: vec![],
            stored_wood: 0,
            unused_food_yield: false,
        });
    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("housing-feasible B167 pauses");
    assert!(matches!(transition, Transition::Paused(_)));
    let food_at_pause = s.good(0, Good::Food);

    let resumed = s
        .resolve_pending(PendingResolution::Custom {
            payload: json!({
                "type": "on_play_optional_pay_food_for_three_animals",
                "confirmed": true,
                "plans": [
                    {
                        "animal": "sheep",
                        "to_pastures": [[0, 1]],
                        "to_stables": [],
                        "pet": false,
                        "cook": 0,
                        "discard": 0,
                        "to_cards": []
                    },
                    {
                        "animal": "boar",
                        "to_pastures": [],
                        "to_stables": [],
                        "pet": false,
                        "cook": 0,
                        "discard": 0,
                        "to_cards": [{"card_id": "A086", "quantity": 1}]
                    },
                    {
                        "animal": "cattle",
                        "to_pastures": [],
                        "to_stables": [],
                        "pet": true,
                        "cook": 0,
                        "discard": 0,
                        "to_cards": []
                    }
                ]
            }),
        })
        .expect("explicit on-card placement succeeds");
    assert_eq!(resumed, Transition::Completed);

    let p0 = s.player(0);
    assert_eq!(s.good(0, Good::Food), food_at_pause - 2);
    assert_eq!(p0.pastures[0].quantity, 2);
    assert!(p0.farm[5].stable_animal.is_none(), "stable stays empty");
    assert_eq!(p0.pet, Some(Animal::Cattle));
    assert_eq!(p0.card_animal_holdings[0].animals, vec![Animal::Boar]);
    assert_eq!(p0.animal_count(Animal::Boar), 1);
    s.game
        .validate()
        .expect("state valid after on-card placement");
}

/// B167-invalid-plan: explicit plans that cook or discard any gained animal,
/// mismatch the species, or miscount are rejected before anything is
/// mutated — the save stays byte-identical and the pending decision survives
/// for a later valid answer.
#[test]
fn b167_cook_discard_or_mismatched_plans_fail_without_state_change() {
    let mut s = stable_sergeant_base();
    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("playing B167 pauses");
    assert!(matches!(transition, Transition::Paused(_)));
    let before = s.game.save_json().expect("paused save_json");

    let plan = |animal: &str| {
        json!({
            "animal": animal,
            "to_pastures": [],
            "to_stables": [],
            "pet": false,
            "cook": 0,
            "discard": 0,
            "to_cards": []
        })
    };

    // (i) Cooking one gained sheep is not an answer to this bundle.
    let mut cook = plan("sheep");
    cook["cook"] = json!(1);
    assert!(s
        .resolve_pending(PendingResolution::Custom {
            payload: json!({"confirmed": true, "plans": [cook, plan("boar"), plan("cattle")]}),
        })
        .is_err());

    // (ii) Discarding one gained animal likewise.
    let mut discard = plan("sheep");
    discard["discard"] = json!(1);
    assert!(s
        .resolve_pending(PendingResolution::Custom {
            payload: json!({"confirmed": true, "plans": [discard, plan("boar"), plan("cattle")]}),
        })
        .is_err());

    // (iii) Species mismatch: a boar plan cannot answer the sheep slot.
    assert!(s
        .resolve_pending(PendingResolution::Custom {
            payload: json!({"confirmed": true, "plans": [plan("boar"), plan("boar"), plan("cattle")]}),
        })
        .is_err());

    // None of the rejected answers mutated anything, and the decision is
    // still pending for a valid one.
    assert_eq!(s.game.save_json().expect("save after rejections"), before);
    assert!(s.game.pending().is_some());
    assert_b167_bundle(&s.game.pending().expect("pending survives").kind);

    let resumed = s
        .resolve_pending(PendingResolution::Custom {
            payload: json!({"confirmed": true}),
        })
        .expect("the pending decision still accepts afterwards");
    assert_eq!(resumed, Transition::Completed);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 2);
    s.game.validate().expect("state valid after late accept");
}

/// B167-acquisition-bonus: accepting the bundle counts as an animal
/// acquisition, so A153 (>= 5 boar -> 3 bonus points) fires when the gained
/// boar lifts the owner to five.
#[test]
fn b167_accept_fires_animal_acquisition_bonus_points() {
    let mut s = Scenario::new(4);
    s.set_round(7)
        .set_good(0, Good::Food, 8)
        .place_played_card(0, "A153")
        .give_hand_card(0, "B167")
        .set_rooms(0, 2)
        // 4 boars fill the 2-cell pasture (capacity 4); the gained fifth
        // therefore needs the empty unfenced stable.
        .add_pasture(0, 0, vec![2, 3], Some(Animal::Boar), 4)
        // Empty second pasture: in the offered placement order the gained
        // sheep claims it first, keeping it free of the boar herd.
        .add_pasture(0, 1, vec![7, 8], None, 0)
        .set_stable(0, 5);
    assert_eq!(s.player(0).animal_acquisition_bonus_points, 0);

    let transition = s
        .apply_with_decisions(Space::Lessons, play_b167())
        .expect("playing B167 as the 2nd occupation pauses");
    assert!(matches!(transition, Transition::Paused(_)));
    assert_b167_bundle(&s.game.pending().expect("bundle pending").kind);
    let food_at_pause = s.good(0, Good::Food);
    // The occupation fee (1 food for the 2nd occupation) was already paid
    // before the pause; the bundle only adds its own 2 food on accept.
    assert_eq!(food_at_pause, 7);

    s.resolve_pending(PendingResolution::Custom {
        payload: json!({"confirmed": true}),
    })
    .expect("accept succeeds");

    assert_eq!(s.good(0, Good::Food), 5);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 5);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 1);
    assert_eq!(s.player(0).animal_acquisition_bonus_points, 3);
    s.game.validate().expect("state valid after A153 fired");
}
