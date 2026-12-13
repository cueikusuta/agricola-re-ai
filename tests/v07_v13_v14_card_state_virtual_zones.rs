//! Integration tests for the V07 (CardStorage), V13 (CardActionSpace), and
//! V14 (VirtualField) common foundations and the 7 newly ported target cards:
//! C070, D075, D116, E070, E072, E080, E161 (B055 and E110 already reside in
//! `counter_cards.rs` on `main`; V07 storage effects are covered via dedicated
//! test cards below).
//!
//! Includes `save_json`/`load_json` round-trip replay verification and
//! `integrity_hash()` tamper detection.

use agricola_re_ai::breeding::BreedingPlan;
use agricola_re_ai::card_state::{CardSpaceId, StoredItem};
use agricola_re_ai::cards::{
    verified_band_c_cards, verified_band_d_cards, verified_band_e_cards, verified_basic_card_set,
    CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Crop, Good, House, Improvement, RoundCard, Space, FARM_CELLS};
use agricola_re_ai::{Config, Game, Observation};

struct FixedHarvestPolicy(FeedingPlan);
impl HarvestDetailPolicy for FixedHarvestPolicy {
    fn plan_feeding(&self, _obs: &Observation) -> FeedingPlan {
        self.0.clone()
    }
    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        BreedingPlan::simple(&obs.public.players[obs.player_id])
    }
}

fn synthetic_v07_refill_card() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "V07_REFILL".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::OnPlayStoreItem {
                item: StoredItem::Good(Good::Food),
                amount: 3,
                irretrievable: false,
                capacity: Some(3),
            },
            CardEffect::AfterWorkerTakeStored {
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
                item: StoredItem::Good(Good::Food),
                amount: 1,
            },
            CardEffect::AfterRenovationRefillStored {
                item: StoredItem::Good(Good::Food),
                refill_to: 3,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn synthetic_v07_irretrievable_card() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "V07_LOCKED".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::HarvestStartStoreItem {
                item: StoredItem::Good(Good::Wood),
                amount: 1,
                irretrievable: true,
            },
            CardEffect::HarvestFeedingGainPerStoredItem {
                item: StoredItem::Good(Good::Wood),
                gain_good: Good::Food,
                gain_per_item: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn all_target_card_set() -> CardSet {
    let mut defs: Vec<CardDefinition> = verified_basic_card_set(2).unwrap().definitions;
    let targets = ["C070", "D075", "D116", "E070", "E072", "E080", "E161"];
    for extra in verified_band_c_cards()
        .into_iter()
        .chain(verified_band_d_cards())
        .chain(verified_band_e_cards())
    {
        if targets.contains(&extra.id.as_str()) && !defs.iter().any(|c| c.id == extra.id) {
            defs.push(extra);
        }
    }
    defs.push(synthetic_v07_refill_card());
    defs.push(synthetic_v07_irretrievable_card());
    CardSet { definitions: defs }
}

fn setup_game_with_card(card_id: &str) -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: true,
    };
    let mut game = Game::with_cards(config, all_target_card_set()).unwrap();
    // Ensure `card_id` is in player 0's hand cleanly while preserving card partition.
    if !game.cards.hands[0].iter().any(|c| c == card_id) {
        if let Some(pos) = game.cards.undealt.iter().position(|c| c == card_id) {
            let moved = game.cards.undealt.remove(pos);
            let swapped = game.cards.hands[0].pop().unwrap();
            game.cards.undealt.push(swapped);
            game.cards.hands[0].push(moved);
        } else if let Some(pos) = game.cards.hands[1].iter().position(|c| c == card_id) {
            let moved = game.cards.hands[1].remove(pos);
            let swapped = game.cards.hands[0].pop().unwrap();
            game.cards.hands[1].push(swapped);
            game.cards.hands[0].push(moved);
        }
    }
    game.start_round().unwrap();
    game.public.active_player = 0;
    game.public.players[0].supply.food = 10;
    game
}

fn give_played_occupations(game: &mut Game, player: usize, count: usize) {
    let mut added = 0;
    let occ_ids: Vec<String> = game
        .cards
        .undealt
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|d| d.kind == CardKind::Occupation)
        })
        .take(count)
        .cloned()
        .collect();
    for id in occ_ids {
        game.cards.undealt.retain(|c| c != &id);
        game.public.players[player].played_cards.push(id);
        added += 1;
    }
    assert_eq!(added, count);
}

fn advance_to_round(game: &mut Game, target_round: u8) {
    while game.public.round < target_round {
        game.start_round().unwrap();
    }
}

fn assert_save_load_roundtrip(game: &Game) {
    game.validate()
        .expect("game must validate before serde roundtrip");
    let saved = serde_json::to_string(game).expect("serde_json::to_string must succeed");
    let restored: Game = serde_json::from_str(&saved).expect("serde_json::from_str must succeed");
    restored
        .validate()
        .expect("restored game must validate after serde roundtrip");
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.integrity_hash(), game.integrity_hash());
    assert_eq!(
        restored.public.card_action_spaces,
        game.public.card_action_spaces
    );
    assert_eq!(
        restored.public.players[0].card_storage,
        game.public.players[0].card_storage
    );
    assert_eq!(
        restored.public.players[0].virtual_fields,
        game.public.players[0].virtual_fields
    );
}

#[test]
fn v07_card_storage_store_take_on_wood_and_refill_on_renovation() {
    let mut game = setup_game_with_card("V07_REFILL");
    give_played_occupations(&mut game, 0, 2);

    // Play V07_REFILL via MeetingPlace -> stores 3 food on card.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "V07_REFILL".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0].card_storage_count("V07_REFILL", StoredItem::Good(Good::Food)),
        3
    );

    // P1 takes DayLaborer.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // P0 uses Forest (wood accumulation space) -> takes 1 food from V07_REFILL.
    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food_before + 1);
    assert_eq!(
        game.public.players[0].card_storage_count("V07_REFILL", StoredItem::Good(Good::Food)),
        2
    );

    // Save/load roundtrip with non-empty card_storage.
    assert_save_load_roundtrip(&game);

    // Renovate P0's wooden house to clay -> refills V07_REFILL back to 3 food.
    game.public.active_player = 0;
    game.public.workers_placed[0] = 0;
    game.public.used.remove(&Space::HouseRedevelopment);
    while !game
        .public
        .revealed
        .contains(&RoundCard::HouseRedevelopment)
    {
        game.start_round().unwrap();
    }
    game.public.players[0].supply.clay = 5;
    game.public.players[0].supply.reed = 5;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[0].card_storage_count("V07_REFILL", StoredItem::Good(Good::Food)),
        3
    );
}

#[test]
fn v07_card_storage_irretrievable_wood_and_feeding_food() {
    let mut game = setup_game_with_card("V07_LOCKED");
    game.public.players[0].supply.wood = 3;

    // Play V07_LOCKED via Lessons.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "V07_LOCKED".into(),
        },
    })
    .unwrap();

    // Trigger harvest at round 4 with e110_place_wood = true.
    advance_to_round(&mut game, 4);
    game.public.active_player = 0;
    game.public.work_quota = vec![1, 1];
    game.public.workers_placed = vec![0, 1];
    game.public.players[0].supply.food = 0;
    game.public.players[1].supply.food = 10;

    let plan = FeedingPlan {
        e110_place_wood: true,
        ..Default::default()
    };
    let policy = FixedHarvestPolicy(plan);
    game.apply_with_harvest_policy(
        Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        },
        &policy,
    )
    .unwrap();

    // 1 wood placed onto V07_LOCKED (irretrievable), and 1 food gained during feeding.
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(
        game.public.players[0].card_storage_count("V07_LOCKED", StoredItem::Good(Good::Wood)),
        1
    );
    // Feeding required 4 food (2 family * 2); V07_LOCKED gave 1 food + 1 raw grain from GrainSeeds = 2 food, so 2 begging cards.
    assert_eq!(game.public.players[0].begging, 2);
    // Verify irretrievable flag rejects taking wood back.
    assert!(game.public.players[0]
        .take_from_card_storage("V07_LOCKED", StoredItem::Good(Good::Wood), 1)
        .is_err());

    assert_save_load_roundtrip(&game);
}

#[test]
fn d116_tree_inspector_owner_only_accumulation_and_quarry_reset() {
    let mut game = setup_game_with_card("D116");
    // Play D116 via Lessons.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D116".into(),
        },
    })
    .unwrap();

    assert_eq!(game.public.card_action_spaces.len(), 1);
    let space_id = CardSpaceId(0);
    let card_space = Space::Card(space_id);

    // Active player is now P1: P1 must NOT see D116's owner-only space and cannot use it.
    assert_eq!(game.public.active_player, 1);
    assert!(!game.available_spaces().contains(&card_space));
    assert!(game
        .apply(Action {
            space: card_space,
            detail: Detail::None,
        })
        .is_err());

    let move_card_to_top = |g: &mut Game, target: RoundCard| {
        if let Some(pos) = g.hidden_round_deck.iter().position(|&c| c == target) {
            let c = g.hidden_round_deck.remove(pos);
            g.hidden_round_deck.push(c);
        }
    };
    let move_non_quarry_to_top = |g: &mut Game| {
        let pos = g
            .hidden_round_deck
            .iter()
            .position(|&c| !matches!(c, RoundCard::WesternQuarry | RoundCard::EasternQuarry))
            .expect("non-quarry round card must remain");
        let c = g.hidden_round_deck.remove(pos);
        g.hidden_round_deck.push(c);
    };

    // Advance two non-quarry rounds so D116 accumulates 2 wood.
    move_non_quarry_to_top(&mut game);
    game.start_round().unwrap();
    assert_eq!(game.public.accumulations.get(&card_space).copied(), Some(1));

    move_non_quarry_to_top(&mut game);
    game.start_round().unwrap();
    assert_eq!(game.public.accumulations.get(&card_space).copied(), Some(2));

    // Owner P0 sees and uses D116 -> collects 2 wood.
    game.public.active_player = 0;
    assert!(game.available_spaces().contains(&card_space));
    let wood_before = game.public.players[0].supply.wood;
    game.apply(Action {
        space: card_space,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, wood_before + 2);
    assert_eq!(game.public.accumulations.get(&card_space).copied(), None);

    // Accumulate 2 wood again, then reveal WesternQuarry -> discards old 2 wood, then +1 new wood.
    move_non_quarry_to_top(&mut game);
    game.start_round().unwrap();
    move_non_quarry_to_top(&mut game);
    game.start_round().unwrap();
    assert_eq!(game.public.accumulations.get(&card_space).copied(), Some(2));

    move_card_to_top(&mut game, RoundCard::WesternQuarry);
    game.start_round().unwrap();
    assert_eq!(
        game.public.accumulations.get(&card_space).copied(),
        Some(1),
        "WesternQuarry reveal discards previously accumulated wood before replenishment"
    );

    assert_save_load_roundtrip(&game);
}

#[test]
fn e161_elder_baker_private_space_and_stone_oven_via_minor() {
    let mut game = setup_game_with_card("E161");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E161".into(),
        },
    })
    .unwrap();

    let card_space = Space::Card(CardSpaceId(0));
    // P1 cannot use P0's private space.
    assert_eq!(game.public.active_player, 1);
    assert!(!game.available_spaces().contains(&card_space));
    assert!(game
        .apply(Action {
            space: card_space,
            detail: Detail::None,
        })
        .is_err());

    // P1 takes DayLaborer, then P0 uses Elder Baker space -> gains 3 grain.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    let grain_before = game.public.players[0].supply.grain;
    assert!(game.available_spaces().contains(&card_space));
    game.apply(Action {
        space: card_space,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.grain, grain_before + 3);

    // P0 can build StoneOven on MeetingPlace (Minor Improvement action), but not ClayOven.
    game.start_round().unwrap();
    game.public.active_player = 0;
    game.public.players[0].supply.clay = 5;
    game.public.players[0].supply.stone = 5;

    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::ClayOven,
                instant_bake: 0,
            },
        })
        .is_err());

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::Buy {
            improvement: Improvement::StoneOven,
            instant_bake: 0,
        },
    })
    .unwrap();
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::StoneOven));

    assert_save_load_roundtrip(&game);
}

#[test]
fn c070_lettuce_patch_virtual_vegetable_field_and_food_conversion() {
    let mut game = setup_game_with_card("C070");
    give_played_occupations(&mut game, 0, 3);
    game.public.players[0].supply.grain = 2;
    game.public.players[0].supply.vegetable = 2;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C070".into(),
        },
    })
    .unwrap();

    // Counts as 1 field, but farm_fields() is still 0 so plowing any empty cell is legal.
    assert_eq!(game.public.players[0].fields(), 1);
    assert_eq!(game.public.players[0].farm_fields(), 0);

    // DetailHints::sow_fields includes FARM_CELLS.
    game.public.active_player = 0;
    let hints = game.detail_hints(Space::GrainUtilization);
    assert!(hints.sow_fields.contains(&FARM_CELLS));

    // Grain is rejected; vegetable is accepted.
    assert!(agricola_re_ai::engine::sow(
        &mut game.public.players[0],
        &[Plant {
            cell: FARM_CELLS,
            crop: Crop::Grain,
            extra: false,
        }],
    )
    .is_err());
    agricola_re_ai::engine::sow(
        &mut game.public.players[0],
        &[Plant {
            cell: FARM_CELLS,
            crop: Crop::Vegetable,
            extra: false,
        }],
    )
    .unwrap();
    assert_eq!(game.public.players[0].virtual_fields[0].remaining, 2);

    // Harvest with c070_convert_food = true -> harvested veg becomes 4 food.
    advance_to_round(&mut game, 4);
    game.public.active_player = 0;
    game.public.work_quota = vec![1, 1];
    game.public.workers_placed = vec![0, 1];
    game.public.players[0].supply.food = 0;
    game.public.players[1].supply.food = 10;
    let plan = FeedingPlan {
        c070_convert_food: true,
        ..Default::default()
    };
    let policy = FixedHarvestPolicy(plan);
    game.apply_with_harvest_policy(
        Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        },
        &policy,
    )
    .unwrap();
    // 4 food from C070 covers 2 family * 2 food -> 0 begging!
    assert_eq!(game.public.players[0].begging, 0);
    assert_eq!(game.public.players[0].virtual_fields[0].remaining, 1);

    assert_save_load_roundtrip(&game);
}

#[test]
fn d075_wood_field_sows_two_wood_slots_as_one_field() {
    let mut game = setup_game_with_card("D075");
    give_played_occupations(&mut game, 0, 1);
    game.public.players[0].supply.wood = 2;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D075".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].fields(), 1);
    assert_eq!(game.public.players[0].virtual_fields.len(), 2);

    // Vegetable rejected; Grain sows wood (3 per slot).
    assert!(agricola_re_ai::engine::sow(
        &mut game.public.players[0],
        &[Plant {
            cell: FARM_CELLS,
            crop: Crop::Vegetable,
            extra: false,
        }],
    )
    .is_err());
    agricola_re_ai::engine::sow(
        &mut game.public.players[0],
        &[
            Plant {
                cell: FARM_CELLS,
                crop: Crop::Grain,
                extra: false,
            },
            Plant {
                cell: FARM_CELLS + 1,
                crop: Crop::Grain,
                extra: false,
            },
        ],
    )
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 0);

    // Harvest yields 2 wood (1 from each slot).
    advance_to_round(&mut game, 4);
    game.public.active_player = 0;
    game.public.work_quota = vec![1, 1];
    game.public.workers_placed = vec![0, 1];
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(game.public.players[0].virtual_fields[0].remaining, 2);
    assert_eq!(game.public.players[0].virtual_fields[1].remaining, 2);

    assert_save_load_roundtrip(&game);
}

#[test]
fn e070_crop_rotation_field_resows_opposite_crop_when_emptied() {
    let mut game = setup_game_with_card("E070");
    give_played_occupations(&mut game, 0, 1);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.vegetable = 1;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E070".into(),
        },
    })
    .unwrap();
    agricola_re_ai::engine::sow(
        &mut game.public.players[0],
        &[Plant {
            cell: FARM_CELLS,
            crop: Crop::Grain,
            extra: false,
        }],
    )
    .unwrap();
    // Simulate last grain remaining (remaining = 1).
    game.public.players[0].virtual_fields[0].remaining = 1;

    advance_to_round(&mut game, 4);
    game.public.active_player = 0;
    game.public.work_quota = vec![1, 1];
    game.public.workers_placed = vec![0, 1];
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;

    let plan = FeedingPlan {
        e070_resow: true,
        ..Default::default()
    };
    let policy = FixedHarvestPolicy(plan);
    game.apply_with_harvest_policy(
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &policy,
    )
    .unwrap();

    // Last grain harvested -> immediately resowed vegetable (remaining = 2).
    assert_eq!(
        game.public.players[0].virtual_fields[0].planted_good,
        Some(Good::Vegetable)
    );
    assert_eq!(game.public.players[0].virtual_fields[0].remaining, 2);
    assert_eq!(game.public.players[0].supply.vegetable, 0);

    assert_save_load_roundtrip(&game);
}

#[test]
fn e072_artichoke_field_grants_food_when_harvested() {
    let mut game = setup_game_with_card("E072");
    give_played_occupations(&mut game, 0, 2);
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.grain = 1;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E072".into(),
        },
    })
    .unwrap();
    agricola_re_ai::engine::sow(
        &mut game.public.players[0],
        &[Plant {
            cell: FARM_CELLS,
            crop: Crop::Grain,
            extra: false,
        }],
    )
    .unwrap();

    advance_to_round(&mut game, 4);
    game.public.active_player = 0;
    game.public.work_quota = vec![1, 1];
    game.public.workers_placed = vec![0, 1];
    game.public.players[0].supply.food = 3; // needs 4 -> E072 +1 food makes 4 -> 0 begging!
    game.public.players[1].supply.food = 10;
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].begging, 0);
    assert_eq!(game.public.players[0].virtual_fields[0].remaining, 2);

    assert_save_load_roundtrip(&game);
}

#[test]
fn e080_rock_garden_sows_three_stone_slots_as_one_field() {
    let mut game = setup_game_with_card("E080");
    game.public.players[0].supply.stone = 3;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E080".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].fields(), 1);
    assert_eq!(game.public.players[0].virtual_fields.len(), 3);

    // Grain rejected; Vegetable sows stone (2 per slot).
    assert!(agricola_re_ai::engine::sow(
        &mut game.public.players[0],
        &[Plant {
            cell: FARM_CELLS,
            crop: Crop::Grain,
            extra: false,
        }],
    )
    .is_err());
    agricola_re_ai::engine::sow(
        &mut game.public.players[0],
        &[
            Plant {
                cell: FARM_CELLS,
                crop: Crop::Vegetable,
                extra: false,
            },
            Plant {
                cell: FARM_CELLS + 1,
                crop: Crop::Vegetable,
                extra: false,
            },
            Plant {
                cell: FARM_CELLS + 2,
                crop: Crop::Vegetable,
                extra: false,
            },
        ],
    )
    .unwrap();
    assert_eq!(game.public.players[0].supply.stone, 0);

    // Harvest yields 3 stone (1 from each slot).
    advance_to_round(&mut game, 4);
    game.public.active_player = 0;
    game.public.work_quota = vec![1, 1];
    game.public.workers_placed = vec![0, 1];
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.stone, 3);
    for vf in game.public.players[0].virtual_fields.iter().take(3) {
        assert_eq!(vf.remaining, 1);
    }

    assert_save_load_roundtrip(&game);
}

#[test]
fn integrity_hash_detects_tampering_in_card_storage_and_virtual_zones() {
    let mut game = setup_game_with_card("V07_REFILL");
    give_played_occupations(&mut game, 0, 2);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "V07_REFILL".into(),
        },
    })
    .unwrap();

    let saved = game.save_json().unwrap();
    // Tamper with stored food count (3 -> 9) in saved JSON.
    let mut val: serde_json::Value = serde_json::from_str(&saved).unwrap();
    val["public"]["players"][0]["card_storage"]["V07_REFILL"]["items"][0][1] = serde_json::json!(9);
    let tampered = serde_json::to_string(&val).unwrap();
    assert!(
        Game::load_json(&tampered).is_err(),
        "tampering with card_storage must fail integrity_hash check"
    );
}

#[test]
fn unmutated_game_with_v13_and_v14_cards_replays_through_save_json_load_json() {
    // Construct a minimal 2-player CardSet containing E080 (V14, free, 0 prereq)
    // and E161 (V13, occupation) alongside verified basic cards, and play
    // purely via legal `Game::apply` calls (zero manual state mutations!).
    let set = all_target_card_set();
    let (seed, sp) = (0u64..1024)
        .find_map(|s| {
            let cfg = Config {
                players: 2,
                seed: s,
                additional_action_space_enabled: false,
            };
            let g = Game::with_cards(cfg, set.clone()).ok()?;
            let sp = g.public.start_player;
            let ok = g.cards.hands[sp].iter().any(|c| c == "E080")
                && g.cards.hands[sp].iter().any(|c| c == "E161");
            if ok {
                Some((s, sp))
            } else {
                None
            }
        })
        .expect("should find a seed where start_player is dealt both E080 and E161");

    let cfg = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(cfg, set).unwrap();
    assert_eq!(game.public.active_player, sp);

    // Turn 1 (start_player): Play E161 (V13 private action space) via Lessons (free first occupation).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E161".into(),
        },
    })
    .unwrap();
    // Turn 2 (other player): DayLaborer.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    // Turn 3 (start_player): Use E161 private card action space (Space::Card(0)) -> gain 3 grain!
    let grain_before = game.public.players[sp].supply.grain;
    game.apply(Action {
        space: Space::Card(CardSpaceId(0)),
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[sp].supply.grain, grain_before + 3);
    // Turn 4 (other player): Forest -> ends round 1 and starts round 2!
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();

    // Round 2 Turn 1 (start_player): Play E080 (V14 Rock Garden, free, 0 prereq) via MeetingPlace.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E080".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[sp].fields(), 1);
    assert_eq!(game.public.players[sp].virtual_fields.len(), 3);

    // Full save_json / load_json WITH COMPLETE EVENT REPLAY VERIFICATION!
    let saved = game.save_json().expect("save_json must succeed");
    let restored = Game::load_json(&saved).expect("full event replay via load_json must succeed");
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.integrity_hash(), game.integrity_hash());
    assert_eq!(restored.public.card_action_spaces.len(), 1);
    assert_eq!(restored.public.players[sp].virtual_fields.len(), 3);
}
