//! C167 家畜買い取り人 (Cattle Buyer) scenario tests for the implemented
//! definition on `main`.
//!
//! `src/cards/band_c.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: C167CattleBuyer }` effect; the
//! implemented handler is `c167_buy_animal` in
//! `src/other_player_interrupt_t3_ops.rs`.
//! In my own words, the printed effect is: whenever another player uses the
//! action space Fencing (柵の建設), the owner may buy exactly 1 animal
//! (sheep/boar/cattle) from the common stock for 1/2/2 food. The animal is
//! housed through the standard placement path (pastures, stables, pet slot;
//! overflow discarded).
//! The printed text itself stays in the ledger transcription
//! (`data/bga-card-base-ledger.csv`, AGENTS §6); the structured contract is
//! `data/bga-card-specs/C167.json`.
//!
//! `tests/` is a protected path in this change, so the scenarios live here.
//! C167 remains out of the normal implemented deal pool. These tests use a
//! separate explicit-hand fixture with the real trigger cards and inert filler
//! definitions to exercise live event dispatch.
//! These tests pin the definition, trigger gates, per-animal food cost,
//! atomic refusal when the owner cannot pay, and the live owner decision.

use crate::cards::{
    card_set_full_catalog, verified_band_c_cards, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Animal, Good, Pasture, Player, Space, Tile};
use crate::other_player_interrupt_t3_ops::{
    c167_buy_animal, c167_buy_animal_with_card_set, OtherPlayerInterruptCardKind,
};
use crate::pending::{PendingResolution, Transition};

const SPEC: &str = include_str!("../../data/bga-card-specs/C167.json");

/// The real C167 definition from the band-C catalog.
fn c167() -> CardDefinition {
    verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C167")
        .expect("C167 must be defined in verified_band_c_cards")
}

/// Rebuild a completed game from its explicit draft and every recorded event.
/// Paused saves are checked separately by `Game::load_json`, which uses the
/// pause-at-end replay path.
fn assert_replay(game: &crate::model::Game) {
    let replay = crate::model::Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .expect("C167 event log must replay from the explicit initial hands");
    assert_eq!(replay.state_hash(), game.state_hash());
}

/// Ordinary fixtures deliberately use B094's non-final Fencing turn. C167
/// is the first pause; B094's established optional follow-up is the second.
/// Decline that follow-up explicitly so the completed event log can be
/// replayed without hiding either decision behind a headless default.
fn decline_b094_followup(game: &mut crate::model::Game) {
    let pending = game
        .pending()
        .expect("B094 follow-up must follow the C167 decision");
    assert!(
        pending.is_stock_protector_offer(),
        "expected B094 after C167, got {:?}",
        pending.kind
    );
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"confirmed":false}),
    })
    .expect("decline B094 follow-up");
    assert!(!game.has_pending(), "ordinary C167 work must be complete");
}

#[test]
fn c167_definition_matches_the_structured_spec() {
    let card = c167();
    assert_eq!(card.kind, CardKind::Occupation, "C167 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::C167CattleBuyer,
        }],
        "exactly the Cattle Buyer interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C167 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "家畜買い取り人");
    assert_eq!(spec["identity"]["name_en"], "Cattle Buyer");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["predicate"],
        "action_space_name"
    );
    assert_eq!(
        spec["effects"][0]["conditions"][0]["params"]["space"],
        "fencing"
    );
    assert_eq!(
        spec["effects"][0]["conditions"][1]["predicate"],
        "other_player_only"
    );
    assert_eq!(spec["effects"][0]["optional"], true);
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
}

#[test]
fn c167_buys_sheep_for_one_food_on_other_fencing() {
    // Seat 0 owns C167; seat 1 uses Fencing. The owner buys exactly 1 sheep
    // for 1 food from the common stock.
    let mut owner = Player::new(0, 1);
    owner.supply.set(Good::Food, 1);

    let gained = c167_buy_animal(&mut owner, 1, 0, Space::Fencing, Animal::Sheep)
        .expect("buy 1 sheep for 1 food on another player's Fencing");
    assert_eq!(gained, Animal::Sheep);
    assert_eq!(owner.supply.get(Good::Food), 0, "owner paid 1 food");
    assert_eq!(
        owner.pet,
        Some(Animal::Sheep),
        "the sheep is housed in the pet slot"
    );
}

#[test]
fn c167_boar_and_cattle_cost_two_food_each() {
    for (animal, cost) in [(Animal::Boar, 2u32), (Animal::Cattle, 2)] {
        let mut owner = Player::new(0, cost);
        c167_buy_animal(&mut owner, 1, 0, Space::Fencing, animal)
            .unwrap_or_else(|e| panic!("buy {animal:?} for {cost} food: {e}"));
        assert_eq!(
            owner.supply.get(Good::Food),
            0,
            "owner paid {cost} food for {animal:?}"
        );
    }
}

#[test]
fn c167_rejects_self_use_wrong_space_and_unaffordable() {
    let mut owner = Player::new(0, 1);
    owner.supply.set(Good::Food, 1);

    // Self use never fires (printed text says ほかのプレイヤー).
    assert!(
        c167_buy_animal(&mut owner, 0, 0, Space::Fencing, Animal::Sheep).is_err(),
        "owner's own Fencing does not trigger"
    );
    assert_eq!(
        owner.supply.get(Good::Food),
        1,
        "no payment on rejected trigger"
    );

    // Wrong space never fires, no payment.
    assert!(
        c167_buy_animal(&mut owner, 1, 0, Space::WesternQuarry, Animal::Sheep).is_err(),
        "Quarry does not trigger C167"
    );
    assert_eq!(owner.supply.get(Good::Food), 1, "no payment on wrong space");

    // Unaffordable purchase is atomically refused: no payment, no animal.
    assert!(
        c167_buy_animal(&mut owner, 1, 0, Space::Fencing, Animal::Cattle).is_err(),
        "2 cattle food is unaffordable with 1 food"
    );
    assert_eq!(owner.supply.get(Good::Food), 1, "no partial purchase");
}

#[test]
fn c167_live_fencing_offer_accepts_one_animal_and_survives_save_reload() {
    let (mut game, _actor) = crate::c167_test_fixture::game_before_fencing(0, false);
    let food_before = game.public.players[0].supply.get(Good::Food);
    let sheep_before = game.public.players[0].animal_count(Animal::Sheep);
    assert!(food_before >= 1, "the fixture owner can afford a sheep");

    let transition = game
        .apply_with_decisions(crate::c167_test_fixture::fencing_action(&game))
        .expect("Fencing must pause for the C167 owner");
    let Transition::Paused(offer) = transition else {
        panic!("C167 did not open its owner decision");
    };
    assert_eq!(offer.player, 0);
    let (_, payload) = offer
        .c167_cattle_buyer_offer()
        .expect("C167 custom offer payload");
    assert_eq!(payload["actor"], 1);

    let saved = game.save_json().expect("paused C167 save");
    let mut restored = crate::model::Game::load_json(&saved).expect("reload paused C167");
    assert!(restored
        .pending()
        .is_some_and(|pending| pending.c167_cattle_buyer_offer().is_some()));
    let before_invalid = restored.clone();
    assert!(restored
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept":true}),
        })
        .is_err());
    assert_eq!(restored.state_hash(), before_invalid.state_hash());

    restored
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept":true,"animal":"sheep"}),
        })
        .expect("accept the offered sheep");
    decline_b094_followup(&mut restored);
    let owner = &restored.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), food_before - 1);
    assert_eq!(owner.animal_count(Animal::Sheep), sheep_before + 1);
    assert!(
        !restored.has_pending(),
        "the same Fencing action must not re-offer C167"
    );
    assert_replay(&restored);
}

#[test]
fn c167_zero_worker_ordinal_cannot_create_a_legacy_offer() {
    let cards = CardSet::new(vec![c167()]);
    let mut players = vec![Player::new(0, 1), Player::new(1, 0)];
    players[0].played_cards.push("C167".to_owned());
    let mut budget = 8;
    let mut uses = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();

    let offer = crate::card_events::dispatch_c167_cattle_buyer_offer(
        &cards,
        1,
        Space::Fencing,
        &mut players,
        &mut budget,
        &mut uses,
        &limits,
        4,
        0,
    )
    .expect("zero ordinal is ignored without an error");

    assert!(offer.is_none());
    assert!(uses.is_empty(), "no legacy marker may be written");
    assert_eq!(budget, 8, "an unperformable legacy offer spends no budget");
}

#[test]
fn c167_forged_offer_cannot_be_declined() {
    let (mut game, _actor) = crate::c167_test_fixture::game_before_fencing(0, false);
    game.apply_with_decisions(crate::c167_test_fixture::fencing_action(&game))
        .expect("open C167");
    let mut forged = game;
    let round = forged.public.round;
    forged
        .pending
        .as_mut()
        .expect("C167 pause")
        .context["round"] = serde_json::json!(round + 1);
    let before = forged.clone();

    assert!(forged
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept":false}),
        })
        .is_err());
    assert_eq!(forged.state_hash(), before.state_hash());
    assert_eq!(forged.integrity_hash(), before.integrity_hash());
}

#[test]
fn c167_live_decline_is_a_no_op_and_headless_cpu_declines() {
    let (mut game, _actor) = crate::c167_test_fixture::game_before_fencing(0, false);
    game.apply_with_decisions(crate::c167_test_fixture::fencing_action(&game))
        .expect("open C167");
    let before = game.clone();
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"accept":false}),
    })
    .expect("decline C167");
    assert_eq!(
        game.public.players[0].supply,
        before.public.players[0].supply
    );
    assert_eq!(
        game.public.players[0].animal_count(Animal::Sheep),
        before.public.players[0].animal_count(Animal::Sheep)
    );
    decline_b094_followup(&mut game);
    assert_replay(&game);

    // Seat 1 owns C167 while seat 2 acts. The one-shot/headless path has a
    // deterministic decline and must not spend the CPU owner's food.
    let (mut cpu_game, _actor) = crate::c167_test_fixture::game_before_fencing(1, false);
    let owner_before = cpu_game.public.players[1].clone();
    cpu_game
        .apply(crate::c167_test_fixture::fencing_action(&cpu_game))
        .expect("headless C167 decline");
    assert!(!cpu_game.has_pending());
    assert_eq!(cpu_game.public.players[1].supply, owner_before.supply);
    assert_eq!(cpu_game.public.players[1].animal_count(Animal::Sheep), 0);
    assert_replay(&cpu_game);
}

#[test]
fn c167_live_web_boundary_preserves_human_but_declines_cpu_owner() {
    let (human_game, _actor) = crate::c167_test_fixture::game_before_fencing(0, false);
    let mut human = human_game.clone();
    let transition = human
        .apply_web_round_boundary(
            crate::c167_test_fixture::fencing_action(&human),
            &SimpleHarvestDetails,
        )
        .expect("live Web boundary applies Fencing");
    assert!(matches!(
        transition,
        Transition::Paused(ref offer) if offer.player == 0
            && offer.c167_cattle_buyer_offer().is_some()
    ));
    let saved = human.save_json().expect("paused Web C167 save");
    let mut restored =
        crate::model::Game::load_json(&saved).expect("Web C167 pause must survive save and replay");
    restored
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept":false}),
        })
        .expect("resolve the reloaded Web C167 offer");
    decline_b094_followup(&mut restored);
    assert_replay(&restored);

    let (cpu_game, _actor) = crate::c167_test_fixture::game_before_fencing(1, false);
    let before = cpu_game.public.players[1].clone();
    let mut cpu = cpu_game;
    cpu.apply_web_round_boundary(
        crate::c167_test_fixture::fencing_action(&cpu),
        &SimpleHarvestDetails,
    )
    .expect("CPU owner uses the headless decline");
    assert!(!cpu.has_pending());
    assert_eq!(cpu.public.players[1].supply, before.supply);
    assert_eq!(
        cpu.public.players[1].animal_count(Animal::Sheep),
        before.animal_count(Animal::Sheep)
    );
    assert_replay(&cpu);
}

#[test]
fn c167_earlier_card_pause_still_reaches_b094_after_c167() {
    let (mut game, actor) = crate::c167_test_fixture::game_before_earlier_pause_c167(0);
    let Transition::Paused(d083) = game
        .apply_with_decisions(crate::c167_test_fixture::fencing_action(&game))
        .expect("Fencing with D083 and C167")
    else {
        panic!("D083 must pause for its gained boar before C167");
    };
    assert!(matches!(
        &d083.kind,
        crate::pending::PendingKind::ChooseAnimalPlacement { .. }
    ));
    let pasture_id = game.public.players[actor]
        .pastures
        .first()
        .expect("D083 Fencing action creates a pasture")
        .id;
    game.resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement {
        plan: crate::engine::AnimalPlan {
            animal: Animal::Boar,
            to_pastures: vec![(pasture_id, 1)],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        },
    })
    .expect("place D083 boar and resume the Fencing chain");
    assert!(
        game.pending()
            .is_some_and(|pending| pending.c167_cattle_buyer_offer().is_some()),
        "C167 must follow the earlier D083 pause"
    );
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"accept":false}),
    })
    .expect("decline C167 after the earlier card pause");
    assert!(
        game.pending()
            .is_some_and(|pending| pending.is_stock_protector_offer()),
        "resolving C167's late FinishPlacement pause must not suppress B094"
    );
    decline_b094_followup(&mut game);
    assert_replay(&game);
}

#[test]
fn c167_live_purchase_uses_pasture_stable_pet_and_overflow_accommodation() {
    let cards = CardSet::default();

    let mut pasture_owner = Player::new(0, 2);
    pasture_owner.supply.set(Good::Food, 2);
    pasture_owner.farm[12].tile = Tile::Pasture { id: 0 };
    pasture_owner.pastures.push(Pasture {
        id: 0,
        cells: vec![12],
        animal: None,
        quantity: 0,
    });
    c167_buy_animal_with_card_set(
        &mut pasture_owner,
        1,
        0,
        Space::Fencing,
        Animal::Sheep,
        &cards,
    )
    .expect("pasture accommodation");
    assert_eq!(pasture_owner.pastures[0].quantity, 1);
    assert_eq!(pasture_owner.pastures[0].animal, Some(Animal::Sheep));
    assert_eq!(pasture_owner.pet, None);
    assert_eq!(pasture_owner.supply.get(Good::Food), 1);

    let mut stable_owner = Player::new(0, 2);
    stable_owner.supply.set(Good::Food, 2);
    stable_owner.farm[2].tile = Tile::Empty;
    stable_owner.farm[2].stable = true;
    c167_buy_animal_with_card_set(
        &mut stable_owner,
        1,
        0,
        Space::Fencing,
        Animal::Boar,
        &cards,
    )
    .expect("stable accommodation");
    assert_eq!(stable_owner.farm[2].stable_animal, Some(Animal::Boar));
    assert_eq!(stable_owner.pet, None);
    assert_eq!(stable_owner.supply.get(Good::Food), 0);

    let mut overflow_owner = Player::new(0, 2);
    overflow_owner.supply.set(Good::Food, 2);
    overflow_owner.pet = Some(Animal::Sheep);
    c167_buy_animal_with_card_set(
        &mut overflow_owner,
        1,
        0,
        Space::Fencing,
        Animal::Sheep,
        &cards,
    )
    .expect("overflow returns to the general supply");
    assert_eq!(overflow_owner.pet, Some(Animal::Sheep));
    assert_eq!(overflow_owner.animal_count(Animal::Sheep), 1);
    assert_eq!(overflow_owner.supply.get(Good::Food), 1);

    let mut card_owner = Player::new(0, 2);
    card_owner.supply.set(Good::Food, 2);
    card_owner.pet = Some(Animal::Sheep);
    card_owner.played_cards.push("FIXTURE_HOLD".to_owned());
    card_owner
        .card_animal_holdings
        .push(crate::card_animal_hold::CardAnimalHolding::new(
            "FIXTURE_HOLD",
            crate::card_animal_hold::SlotKind::Mixed,
            crate::card_animal_hold::SlotCapacity::Fixed(1),
        ));
    c167_buy_animal_with_card_set(&mut card_owner, 1, 0, Space::Fencing, Animal::Boar, &cards)
        .expect("card-held accommodation");
    assert_eq!(card_owner.pet, Some(Animal::Sheep));
    assert_eq!(
        card_owner.card_animal_holdings[0].animals,
        vec![Animal::Boar]
    );
    assert_eq!(card_owner.supply.get(Good::Food), 1);
}

#[test]
fn c167_primitive_placement_failure_is_atomic() {
    let mut owner = Player::new(0, 1);
    owner.supply.set(Good::Food, 1);
    owner.pet = Some(Animal::Boar);
    let cells = vec![0, 1, 2, 3];
    for cell in &cells {
        owner.farm[*cell].tile = Tile::Pasture { id: 0 };
    }
    owner.pastures.push(Pasture {
        id: 0,
        cells,
        animal: Some(Animal::Sheep),
        // Deliberately invalid pre-existing overflow: the automatic plan can
        // only discard the new animal, and placement must reject the farm.
        quantity: 9,
    });
    let before = owner.clone();
    assert!(c167_buy_animal(
        &mut owner,
        1,
        0,
        Space::Fencing,
        Animal::Sheep,
    )
    .is_err());
    assert_eq!(owner, before, "failed placement must roll back payment");
}

#[test]
fn c167_live_purchase_awards_real_acquisition_bonus_and_is_atomic_on_failure() {
    let cards = card_set_full_catalog();
    let mut owner = Player::new(0, 5);
    owner.supply.set(Good::Food, 5);
    owner.played_cards.push("B154".to_owned());
    let cells = vec![0, 1, 2, 3];
    for cell in &cells {
        owner.farm[*cell].tile = Tile::Pasture { id: 0 };
    }
    owner.pastures.push(Pasture {
        id: 0,
        cells,
        animal: Some(Animal::Sheep),
        quantity: 6,
    });
    let food_before = owner.supply.get(Good::Food);
    c167_buy_animal_with_card_set(&mut owner, 1, 0, Space::Fencing, Animal::Sheep, &cards)
        .expect("seventh sheep crosses B154 threshold");
    assert_eq!(owner.pastures[0].quantity, 7);
    assert_eq!(owner.animal_acquisition_bonus_points, 3);
    assert_eq!(owner.supply.get(Good::Food), food_before - 1 + 2);
    assert!(owner.animal_acquisition_bonus_fired.contains("B154"));

    let mut poor = Player::new(0, 1);
    poor.supply.set(Good::Food, 1);
    let before = poor.clone();
    assert!(
        c167_buy_animal_with_card_set(&mut poor, 1, 0, Space::Fencing, Animal::Cattle, &cards,)
            .is_err()
    );
    assert_eq!(
        poor, before,
        "failed payment must not commit a partial purchase"
    );
}
