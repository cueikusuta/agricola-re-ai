use super::*;
use crate::cards::{verified_band_a_cards, CardDefinition, CardKind, CardSet, CardState};
use crate::model::{Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn set_with_a052() -> CardSet {
    CardSet {
        definitions: verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == "A052")
            .collect(),
    }
}

fn a052_definition() -> CardDefinition {
    set_with_a052()
        .definitions
        .into_iter()
        .next()
        .expect("A052 must exist in band A")
}

#[test]
fn a052_definition_matches_spec() {
    let card = a052_definition();
    assert_eq!(card.id, "A052");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert!(card.effects.iter().any(|e| matches!(
        e,
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
            space: Space::Forest,
            accumulation: Space::PigMarket,
            min: 1,
            good: Good::Food,
            amount: 2
        }
    )));
    assert!(card.effects.iter().any(|e| matches!(
        e,
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
            space: Space::Copse,
            ..
        }
    )));
    assert!(card.effects.iter().any(|e| matches!(
        e,
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
            space: Space::Grove,
            ..
        }
    )));
}

// Dispatcher-level helper mirroring the engine's after-worker call site.
fn dispatch(
    set: &CardSet,
    actor: usize,
    space: Space,
    mut players: Vec<Player>,
    boars: u32,
) -> Vec<Player> {
    // Card ownership is set explicitly by each test; this helper does not
    // auto-grant A052 to every seat.
    let mut cards = CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let mut animal_accumulations = BTreeMap::new();
    if boars > 0 {
        animal_accumulations.insert(Space::PigMarket, boars);
    }
    dispatch_after_worker(
        set,
        actor,
        space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .expect("dispatch_after_worker must succeed");
    players
}

#[test]
fn a052_forest_with_one_boar_grants_two_food() {
    let set = set_with_a052();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("A052".to_string());
    let players = dispatch(&set, 0, Space::Forest, players, 1);
    assert_eq!(
        players[0].supply.food, 2,
        "Forest + pig market >= 1 grants 2 food"
    );
    assert_eq!(players[1].supply.food, 0, "no card, no grant");
}

#[test]
fn a052_copse_with_one_boar_grants_two_food() {
    let set = set_with_a052();
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("A052".to_string());
    let players = dispatch(&set, 0, Space::Copse, players, 1);
    assert_eq!(
        players[0].supply.food, 2,
        "Copse + pig market >= 1 grants 2 food"
    );
}

#[test]
fn a052_grove_with_one_boar_grants_two_food() {
    let set = set_with_a052();
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("A052".to_string());
    let players = dispatch(&set, 0, Space::Grove, players, 1);
    assert_eq!(
        players[0].supply.food, 2,
        "Grove + pig market >= 1 grants 2 food"
    );
}

#[test]
fn a052_wood_space_without_boars_grants_nothing() {
    let set = set_with_a052();
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("A052".to_string());
        let players = dispatch(&set, 0, space, players, 0);
        assert_eq!(
            players[0].supply.food, 0,
            "{space:?} with an empty pig market grants nothing"
        );
    }
}

#[test]
fn a052_non_wood_space_with_boars_grants_nothing() {
    let set = set_with_a052();
    for space in [Space::DayLaborer, Space::ClayPit, Space::SheepMarket] {
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("A052".to_string());
        let players = dispatch(&set, 0, space, players, 1);
        assert_eq!(
            players[0].supply.food, 0,
            "{space:?} must not trigger A052 even with boars on the pig market"
        );
    }
}

#[test]
fn a052_only_card_owner_benefits() {
    let set = set_with_a052();
    // Seat 0 owns A052 but is NOT the actor; seat 1 is the actor using
    // Forest but does not own the card. Only actor-owned cards fire, so
    // neither seat gains food.
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("A052".to_string());
    let players = dispatch(&set, 1, Space::Forest, players, 1);
    assert_eq!(
        players[0].supply.food, 0,
        "owner but not actor gets nothing"
    );
    assert_eq!(players[1].supply.food, 0, "actor without card gets nothing");
}

// --- P0: production (dispatcher) path tests for on_play plow_field ---
// These drive the real play transaction
// `play_validate_pay` -> `card_zones::play_from_hand` -> `dispatch_play`
// (Phase 2 Before), the same path the engine takes for a card played from
// hand. The legacy `cards::play` path is kept as the control.

fn plow_card_def(id: &str, fields: u32, adjacent: bool, vegetable_only: bool) -> CardDefinition {
    let effects = vec![CardEffect::OnPlayPlowField {
        fields,
        adjacent,
        vegetable_only,
    }];
    CardDefinition {
        use_limit: None,
        id: id.to_string(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects,
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

fn plow_set() -> CardSet {
    CardSet {
        definitions: vec![
            plow_card_def("A002", 1, true, false),
            plow_card_def("B068", 1, true, true),
            plow_card_def("C017", 1, false, false),
            CardDefinition {
                use_limit: None,
                id: "occ_test_1".to_string(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "occ_test_2".to_string(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ],
    }
}

// Drive one card play through the production dispatcher path and return
// the resulting player state.
fn run_dispatcher_path(
    set: &CardSet,
    card_id: &str,
    kind: CardKind,
    fee: u32,
    player: Player,
    round: u8,
) -> Result<Player, String> {
    let mut cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec![card_id.to_string()]],
        undealt: vec![],
    };
    let mut players = vec![player];
    let mut market: Vec<crate::model::Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    {
        let mut ctx = crate::card_zones::CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        crate::cards::play_validate_pay(
            set,
            &mut ctx.cards.hands[0],
            &mut ctx.players[0],
            card_id,
            kind,
            0,
            fee,
        )?;
        crate::card_zones::play_from_hand(&mut ctx, 0, card_id)?;
        dispatch_play(
            set,
            0,
            card_id,
            0,
            ctx.cards,
            ctx.players,
            ctx.improvement_market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )?;
    }
    Ok(players.remove(0))
}

#[test]
fn a002_engine_path_plows_one_field() {
    let set = plow_set();

    // Control: legacy cards::play path still works (pre-existing behaviour).
    let mut legacy_hand = vec!["A002".to_string()];
    let mut legacy = Player::new(0, 2);
    crate::cards::play(
        &set,
        &mut legacy_hand,
        &mut legacy,
        "A002",
        CardKind::MinorImprovement,
        0,
        0,
    )
    .unwrap();
    assert_eq!(legacy.fields(), 1, "legacy path must plow 1 field");

    // Production dispatcher path: A002 plows exactly 1 field.
    let player = Player::new(0, 2);
    let player =
        run_dispatcher_path(&set, "A002", CardKind::MinorImprovement, 0, player, 1).unwrap();
    assert_eq!(
        player.fields(),
        1,
        "dispatcher path must plow 1 field for A002"
    );
    assert_eq!(player.vegetable_only_fields.len(), 0);
}

#[test]
fn b068_engine_path_creates_vegetable_only_field() {
    let set = plow_set();
    let mut player = Player::new(0, 1);
    player.played_cards = vec!["occ_test_1".to_string(), "occ_test_2".to_string()];

    let player =
        run_dispatcher_path(&set, "B068", CardKind::MinorImprovement, 0, player, 1).unwrap();
    assert_eq!(
        player.fields(),
        1,
        "dispatcher path must plow 1 field for B068"
    );
    assert_eq!(
        player.vegetable_only_fields.len(),
        1,
        "B068 field must be recorded as vegetable-only"
    );
    let veg_cell = *player.vegetable_only_fields.iter().next().unwrap();

    // Grain is rejected on the vegetable-only field...
    let mut p = player.clone();
    let res = crate::engine::sow(
        &mut p,
        &[crate::engine::Plant {
            cell: veg_cell,
            crop: crate::model::Crop::Grain,
            extra: false,
        }],
    );
    assert!(res.is_err(), "grain sow on vegetable-only field must fail");

    // ...while vegetable is accepted.
    let mut p = player;
    p.supply.vegetable = 1;
    crate::engine::sow(
        &mut p,
        &[crate::engine::Plant {
            cell: veg_cell,
            crop: crate::model::Crop::Vegetable,
            extra: false,
        }],
    )
    .unwrap();
    assert!(
        matches!(
            p.farm[veg_cell].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                ..
            }
        ),
        "vegetable sow on vegetable-only field must succeed"
    );
}

#[test]
fn c017_engine_path_plows_one_field_without_adjacency() {
    let set = plow_set();
    let mut player = Player::new(0, 0);
    // Exactly 3 fields in advance (C017's ExactFieldCount(3) prerequisite).
    for cell in [1usize, 2, 3] {
        player.farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    assert_eq!(player.fields(), 3);

    let player =
        run_dispatcher_path(&set, "C017", CardKind::MinorImprovement, 0, player, 1).unwrap();
    assert_eq!(
        player.fields(),
        4,
        "dispatcher path must plow 1 field for C017"
    );
}

#[test]
fn a002_engine_path_fails_when_no_empty_cell() {
    let set = plow_set();
    let mut player = Player::new(0, 2);
    // Fill the farm so no plowable cell remains.
    for cell in player.farm.iter_mut() {
        cell.tile = Tile::Room;
    }
    let err =
        run_dispatcher_path(&set, "A002", CardKind::MinorImprovement, 0, player, 1).unwrap_err();
    assert!(
        err.contains("no empty cell available for plowing"),
        "dispatcher path must fail when no cell is available: {err}"
    );
}

#[test]
fn plow_field_effect_fires_once_per_card_via_dispatcher() {
    // Two different plow cards played sequentially via the dispatcher:
    // each dispatch_play must resolve its own Before-phase effect exactly
    // once (second pass, single triggerable), never twice.
    let set = plow_set();
    let mut player = Player::new(0, 4);
    player.played_cards = vec!["occ_test_1".to_string(), "occ_test_2".to_string()];

    let player =
        run_dispatcher_path(&set, "A002", CardKind::MinorImprovement, 0, player, 1).unwrap();
    assert_eq!(player.fields(), 1, "first card must plow exactly 1 field");

    let mut player = player;
    player.supply.food = 1;
    let player =
        run_dispatcher_path(&set, "B068", CardKind::MinorImprovement, 0, player, 1).unwrap();
    assert_eq!(
        player.fields(),
        2,
        "second card must plow exactly 1 field (no double execution)"
    );
}

#[test]
fn plow_field_no_double_execution_with_multiple_triggerable() {
    // Two triggerable OnPlayPlowField effects resolved through the
    // execute_chosen_triggers fallback (>=2 triggerable, pause not
    // permitted): each card's effect must run exactly once and the second
    // pass must be skipped, so total fields placed == 2 (not 4).
    let set = CardSet {
        definitions: vec![
            plow_card_def("plow_a", 1, false, false),
            plow_card_def("plow_b", 1, false, false),
        ],
    };
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards = vec!["plow_a".to_string(), "plow_b".to_string()];
    let all_players = players.clone();
    let mut card_accumulations = BTreeMap::new();
    let mut ctx = DispatchContext {
        card_set: &set,
        player: &mut players[0],
        card_accumulations: &mut card_accumulations,
        cards: &mut crate::cards::CardState {
            discarded: Default::default(),
            hands: vec![vec![]],
            undealt: vec![],
        },
        improvement_market: &mut vec![],
        delayed_well: &mut BTreeMap::new(),
        round: 1,
        start_player: 0,
        used_spaces: &BTreeSet::new(),
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget: &mut 64u32,
        card_uses: &mut BTreeMap::new(),
        card_uses_game: &mut BTreeMap::new(),
        card_use_limits: &BTreeMap::new(),
        pending: &mut None,
        actor: 0,
        card_owner: 0,
        beneficiary: 0,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        animal_accumulations_mut: None,
        space_extra_goods: None,
        card_stacks: None,
        player_count: 2,
    };
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: BTreeSet::new(),
        site: EventKind::CardPlayed,
        event_kind: EventKind::CardPlayed,
        revealed_round_cards: vec![],
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
    };
    resolve_phase(
        &mut ctx,
        0,
        TriggerPhase::Before,
        &trigger,
        &all_players,
        false,
    )
    .unwrap();
    assert_eq!(
        players[0].fields(),
        2,
        "each of two triggerable plow effects must execute exactly once"
    );
}
