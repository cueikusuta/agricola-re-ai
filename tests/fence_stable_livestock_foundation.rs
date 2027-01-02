//! Verification contract for `docs/vocab-design/fence-stable-livestock-six-cards.md`
//! P0 common foundation (Issue #807):
//! - D-1 / D-2 / D-3 / D-7: pre-action snapshot construction delta helpers
//! - D-4: personal stable stock budget ledger (`stables_removed_from_stock`,
//!   `stables_budget_used`, `return_stables_to_supply`) and `ReturnStables` pending protocol
//! - D-5: `BreedingPlan::e090_plows` and `offspring_at_least`
//! - D-9: generalized player-count eligibility table (`card_allowed_for_player_count`)

use agricola_re_ai::breeding::{BirthChoice, BirthDestination, BreedingPlan};
use agricola_re_ai::card_events::{
    fences_built_this_event, new_pasture_created, new_pastures, rooms_built_this_turn,
    stables_built_this_turn, PhaseTriggerData,
};
use agricola_re_ai::cards::card_allowed_for_player_count;
use agricola_re_ai::model::{
    validate_player_state, Animal, Config, Game, Good, Pasture, Player, RoundSpacePayload, Space,
    Tile,
};
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution};
use agricola_re_ai::registry::EventKind;
use std::collections::BTreeSet;

fn make_trigger(site: EventKind, previous: Option<Player>) -> PhaseTriggerData {
    PhaseTriggerData {
        space: Some(Space::Fencing),
        improvement: None,
        baked: false,
        previous_player: previous,
        used_spaces: BTreeSet::new(),
        site,
        event_kind: site,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
        worker_is_last: false,
        worker_gain: None,
        d074_wood_paid: 0,
        d074_qualifying: false,
    }
}

#[test]
fn snapshot_helpers_detect_new_pastures_and_exclude_splits_or_extensions() {
    let mut prev = Player::new(0, 0);
    prev.pastures.push(Pasture {
        id: 0,
        cells: vec![0, 1],
        animal: None,
        quantity: 0,
    });

    let mut curr = prev.clone();
    // Split/extension of existing pasture (shares cells 0, 1) -> NOT new.
    curr.pastures[0].cells = vec![0];
    curr.pastures.push(Pasture {
        id: 1,
        cells: vec![1, 2],
        animal: None,
        quantity: 0,
    });
    // Brand-new 4-cell pasture -> NEW.
    curr.pastures.push(Pasture {
        id: 2,
        cells: vec![5, 6, 10, 11],
        animal: None,
        quantity: 0,
    });
    // Brand-new 4-cell pasture #2 -> NEW.
    curr.pastures.push(Pasture {
        id: 3,
        cells: vec![8, 9, 13, 14],
        animal: None,
        quantity: 0,
    });
    // Brand-new 2-cell pasture -> NEW (matches min_spaces=1, not 4).
    curr.pastures.push(Pasture {
        id: 4,
        cells: vec![3, 4],
        animal: None,
        quantity: 0,
    });

    let trigger = make_trigger(EventKind::WorkerPlaced, Some(prev));
    let created = new_pastures(&trigger, &curr);
    let ids: Vec<u8> = created.iter().map(|p| p.id).collect();
    assert_eq!(ids, vec![2, 3, 4]);
    assert!(new_pasture_created(&trigger, &curr, 4));
    assert!(new_pasture_created(&trigger, &curr, 1));
    assert!(!new_pasture_created(&trigger, &curr, 5));

    // Fail closed on wrong EventKind or missing snapshot.
    let wrong_site = make_trigger(EventKind::RoundStart, trigger.previous_player.clone());
    assert!(new_pastures(&wrong_site, &curr).is_empty());
    assert!(!new_pasture_created(&wrong_site, &curr, 1));

    let missing_prev = make_trigger(EventKind::WorkerPlaced, None);
    assert!(new_pastures(&missing_prev, &curr).is_empty());
    assert!(!new_pasture_created(&missing_prev, &curr, 1));
}

#[test]
fn snapshot_helpers_count_rooms_stables_and_fences_built_this_turn() {
    let prev = Player::new(0, 0);
    let mut curr = prev.clone();
    // Build 1 room, 1 farm stable, 1 reserved future stable, and 4 fences.
    curr.farm[2].tile = Tile::Room;
    curr.farm[3].stable = true;
    curr.schedule_round_space_delivery(5, "TEST", RoundSpacePayload::Stable);
    curr.fences = BTreeSet::from([(0, 1), (0, 2), (1, 3), (2, 3)]);

    let trigger = make_trigger(EventKind::WorkerPlaced, Some(prev));
    assert_eq!(rooms_built_this_turn(&trigger, &curr), 1);
    // Reserved future stable is NOT counted as built this turn.
    assert_eq!(stables_built_this_turn(&trigger, &curr), 1);
    assert_eq!(fences_built_this_event(&trigger, &curr), Some(4));

    // Fail closed on missing snapshot or wrong site.
    let no_prev = make_trigger(EventKind::WorkerPlaced, None);
    assert_eq!(rooms_built_this_turn(&no_prev, &curr), 0);
    assert_eq!(stables_built_this_turn(&no_prev, &curr), 0);
    assert_eq!(fences_built_this_event(&no_prev, &curr), None);

    let wrong_site = make_trigger(EventKind::Harvest, trigger.previous_player.clone());
    assert_eq!(rooms_built_this_turn(&wrong_site, &curr), 0);
    assert_eq!(stables_built_this_turn(&wrong_site, &curr), 0);
    assert_eq!(fences_built_this_event(&wrong_site, &curr), None);
}

#[test]
fn stable_stock_budget_ledger_enforces_four_limit_and_v5_hash_compat() {
    let game = Game::new(Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    });
    let saved = game.save_json().unwrap();
    assert!(
        !saved.contains("stables_removed_from_stock"),
        "zero stables_removed_from_stock must be omitted from save JSON"
    );

    let mut player = Player::new(0, 0);
    assert_eq!(player.stables_budget_used(), 0);
    assert_eq!(player.stables_remaining_in_stock(), 4);

    // Permanently remove 3 stables from personal stock (B149 pattern).
    player.remove_stables_from_stock(3).unwrap();
    assert_eq!(player.stables_budget_used(), 3);
    assert_eq!(player.stables_remaining_in_stock(), 1);
    // Removing 2 more fails closed without mutating state.
    assert!(player.remove_stables_from_stock(2).is_err());
    assert_eq!(player.stables_removed_from_stock, 3);

    // Building 1 stable fills the 4-stable budget.
    player.farm[2].stable = true;
    assert_eq!(player.stables_budget_used(), 4);
    assert_eq!(player.stables_remaining_in_stock(), 0);
    assert!(validate_player_state(&[2], &[0], 0, &player).is_ok());

    // Reserving another stable on a future round space must fail.
    assert!(player
        .reserve_round_space_delivery(1, 3, "TEST", RoundSpacePayload::Stable)
        .is_err());

    // Exceeding 4 total stables fails player state validation.
    player.farm[3].stable = true;
    assert!(validate_player_state(&[2], &[0], 0, &player).is_err());
}

#[test]
fn return_stables_to_supply_enforces_capacity_and_pending_protocol() {
    let mut player = Player::new(0, 0);
    player.farm[2].stable = true;
    player.farm[3].stable = true;
    player.farm[3].stable_animal = Some(Animal::Sheep);
    // Pasture on cell 4 with a stable (capacity 4) holding 3 sheep.
    player.farm[4].tile = Tile::Pasture { id: 0 };
    player.farm[4].stable = true;
    player.pastures.push(Pasture {
        id: 0,
        cells: vec![4],
        animal: Some(Animal::Sheep),
        quantity: 3,
    });

    // Reject returning unenclosed stable holding an animal (atomic).
    assert!(player
        .return_stables_to_supply(&[2, 3], Some((Good::Wood, 3)))
        .is_err());
    assert!(player.farm[2].stable);
    assert_eq!(player.supply.wood, 0);

    // Reject returning pasture stable when removal drops capacity from 4 -> 2 (< 3 sheep).
    assert!(player
        .return_stables_to_supply(&[4], Some((Good::Wood, 3)))
        .is_err());
    assert!(player.farm[4].stable);
    assert_eq!(player.supply.wood, 0);

    // Returning cell 2 succeeds and grants 3 wood.
    let returned = player
        .return_stables_to_supply(&[2], Some((Good::Wood, 3)))
        .unwrap();
    assert_eq!(returned, 1);
    assert!(!player.farm[2].stable);
    assert_eq!(player.supply.wood, 3);

    // PendingKind::ReturnStables protocol: default is decline (empty), validation enforces bounds/max/uniqueness.
    let kind = PendingKind::ReturnStables {
        source_card: "E076".into(),
        valid_sites: vec![2, 3, 4, 6],
        max: 3,
        gain_per_stable: Some((Good::Wood, 3)),
    };
    assert_eq!(
        kind.default_resolution(),
        Some(PendingResolution::ReturnStables {
            site_indices: Vec::new()
        })
    );
    let decision = PendingDecision {
        id: 1,
        player: 0,
        kind,
        state_hash_before: String::new(),
        context: serde_json::Value::Null,
        continuation: Default::default(),
    };
    assert!(decision
        .validate_resolution(&PendingResolution::ReturnStables {
            site_indices: vec![]
        })
        .is_ok());
    assert!(decision
        .validate_resolution(&PendingResolution::ReturnStables {
            site_indices: vec![0, 2]
        })
        .is_ok());
    assert!(decision
        .validate_resolution(&PendingResolution::ReturnStables {
            site_indices: vec![0, 1, 2, 3]
        })
        .is_err());
    assert!(decision
        .validate_resolution(&PendingResolution::ReturnStables {
            site_indices: vec![1, 1]
        })
        .is_err());
    assert!(decision
        .validate_resolution(&PendingResolution::ReturnStables {
            site_indices: vec![9]
        })
        .is_err());
}

#[test]
fn breeding_plan_e090_plows_validates_offspring_food_and_adjacency() {
    let mut player = Player::new(0, 0);
    // Two pastures: 2 sheep + 2 boar -> 2 breeding species.
    player.farm[2].tile = Tile::Pasture { id: 0 };
    player.farm[3].tile = Tile::Pasture { id: 0 };
    player.farm[4].tile = Tile::Pasture { id: 1 };
    player.farm[9].tile = Tile::Pasture { id: 1 };
    player.pastures.push(Pasture {
        id: 0,
        cells: vec![2, 3],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });
    player.pastures.push(Pasture {
        id: 1,
        cells: vec![4, 9],
        animal: Some(Animal::Boar),
        quantity: 2,
    });
    player.supply.food = 2;
    player.played_cards.push("E090".into()); // 肥料収集家 played: enables e090 plows

    let base_plan = BreedingPlan::simple(&player);
    assert!(base_plan.offspring_at_least(2));
    assert!(!base_plan.offspring_at_least(3));
    let json = serde_json::to_string(&base_plan).unwrap();
    assert!(
        !json.contains("e090_plows"),
        "zero e090_plows must be omitted from BreedingPlan JSON"
    );

    // Without E090 played, e090_plows fails closed even with valid offspring/food.
    let mut no_e090 = base_plan.clone();
    no_e090.e090_plows = 1;
    let mut unplayed = player.clone();
    unplayed.played_cards.clear();
    assert!(no_e090.apply(&mut unplayed).is_err());
    assert_eq!(unplayed.fields(), 0);
    assert_eq!(unplayed.supply.food, 2);

    // Requesting more than one plow per harvest fails closed (the printed card
    // pays once per breeding phase; see E090_MAX_PLOWS_PER_HARVEST).
    let mut over_max = base_plan.clone();
    over_max.e090_plows = 2;
    assert!(over_max.apply(&mut player).is_err());
    assert_eq!(player.fields(), 0);
    assert_eq!(player.supply.food, 2);

    // Requesting 1 plow with no food fails closed atomically (no births or plows applied).
    let mut no_food = base_plan.clone();
    no_food.e090_plows = 1;
    let mut broke = player.clone();
    broke.supply.food = 0;
    assert!(no_food.apply(&mut broke).is_err());
    assert_eq!(broke.fields(), 0);
    assert_eq!(broke.supply.food, 0);
    assert_eq!(broke.animal_count(Animal::Sheep), 2);

    // Requesting 1 plow succeeds: spends 1 food and plows 1 adjacent field.
    let mut valid = base_plan.clone();
    valid.e090_plows = 1;
    valid.apply(&mut player).unwrap();
    assert_eq!(player.fields(), 1);
    assert_eq!(player.supply.food, 1);
    assert_eq!(player.animal_count(Animal::Sheep), 3);
    assert_eq!(player.animal_count(Animal::Boar), 3);

    // With only 1 breeding species, e090_plows >= 1 fails closed.
    let mut one_species = Player::new(0, 0);
    one_species.farm[2].tile = Tile::Pasture { id: 0 };
    one_species.farm[3].tile = Tile::Pasture { id: 0 };
    one_species.pastures.push(Pasture {
        id: 0,
        cells: vec![2, 3],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });
    one_species.supply.food = 3;
    let plan_one = BreedingPlan {
        births: vec![BirthChoice {
            species: Animal::Sheep,
            destination: BirthDestination::Pasture(0),
        }],
        before_birth: None,
        e090_plows: 1,
    };
    assert!(!plan_one.offspring_at_least(2));
    assert!(plan_one.apply(&mut one_species).is_err());
    assert_eq!(one_species.fields(), 0);
    assert_eq!(one_species.supply.food, 3);
}

#[test]
fn card_allowed_for_player_count_gates_3p_and_4p_cards() {
    assert!(!card_allowed_for_player_count("B149", 2));
    assert!(!card_allowed_for_player_count("B149", 3));
    assert!(card_allowed_for_player_count("B149", 4));

    assert!(!card_allowed_for_player_count("C132", 2));
    assert!(card_allowed_for_player_count("C132", 3));

    assert!(!card_allowed_for_player_count("A145", 2));
    assert!(card_allowed_for_player_count("A145", 3));

    assert!(!card_allowed_for_player_count("A157", 2));
    assert!(!card_allowed_for_player_count("A157", 3));
    assert!(card_allowed_for_player_count("A157", 4));

    assert!(!card_allowed_for_player_count("A167", 2));
    assert!(!card_allowed_for_player_count("A167", 3));
    assert!(card_allowed_for_player_count("A167", 4));

    assert!(card_allowed_for_player_count("A083", 2));
}
