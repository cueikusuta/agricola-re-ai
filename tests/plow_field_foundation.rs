//! Integration and unit tests for the `operation: plow_field` common foundation
//! (`CardEffect::PlowField`, `PlowFieldTrigger`) and the 3 target cards:
//! - A017 (開墾鋤 / Reclamation Plow)
//! - B020 (鎖状農具 / Chain Float, already registered on main via RoundSpacePayload::FieldTile)
//! - D017 (ドリル鍬 / Drill Harrow)

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
    PlowFieldTrigger, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, Plant};
use agricola_re_ai::model::{
    Animal, Crop, Good, Improvement, RoundCard, RoundSpacePayload, Space, Tile,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::{Config, Game};

fn all_band_cards() -> Vec<CardDefinition> {
    let mut all = Vec::new();
    all.extend(verified_band_a_cards());
    all.extend(verified_band_b_cards());
    all.extend(verified_band_c_cards());
    all.extend(verified_band_d_cards());
    all.extend(verified_band_e_cards());
    all
}

fn new_game_with_cards(extra_defs: Vec<CardDefinition>, hand0_prefix: &[&str], round: u8) -> Game {
    let mut definitions = verified_basic_card_set(2).expect("base 2p set").definitions;
    for def in extra_defs {
        if !definitions.iter().any(|d| d.id == def.id) {
            definitions.push(def);
        }
    }
    let mut hand0: Vec<String> = hand0_prefix.iter().map(|s| (*s).to_string()).collect();
    let mut hand1: Vec<String> = Vec::new();
    let mut occ0 = hand0
        .iter()
        .filter(|id| {
            definitions
                .iter()
                .find(|d| &d.id == *id)
                .is_some_and(|d| d.kind == CardKind::Occupation)
        })
        .count();
    let mut min0 = hand0.len() - occ0;
    let mut occ1 = 0usize;
    let mut min1 = 0usize;
    for def in &definitions {
        if hand0.contains(&def.id) {
            continue;
        }
        match def.kind {
            CardKind::Occupation => {
                if occ0 < 7 {
                    hand0.push(def.id.clone());
                    occ0 += 1;
                } else if occ1 < 7 {
                    hand1.push(def.id.clone());
                    occ1 += 1;
                }
            }
            CardKind::MinorImprovement => {
                if min0 < 7 {
                    hand0.push(def.id.clone());
                    min0 += 1;
                } else if min1 < 7 {
                    hand1.push(def.id.clone());
                    min1 += 1;
                }
            }
            // MultiType cards (D025) never sit in a starting hand and stay
            // out of the deal pool via the registry gate.
            CardKind::MultiType => {}
        }
    }
    let set = CardSet { definitions };
    let hands = vec![hand0, hand1];
    let mut g = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 42,
            ..Config::default()
        },
        set,
        hands,
    )
    .expect("new game");
    while g.public.round < round {
        g.start_round().expect("advance round");
    }
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.start_player = 0;
    g
}

fn new_game_with_hand(card_ids: &[&str], round: u8) -> Game {
    let all = all_band_cards();
    let extra: Vec<CardDefinition> = card_ids
        .iter()
        .map(|id| {
            all.iter()
                .find(|d| d.id == *id)
                .unwrap_or_else(|| panic!("missing card definition {id}"))
                .clone()
        })
        .collect();
    new_game_with_cards(extra, card_ids, round)
}

fn play_minor(g: &mut Game, card_id: &str) {
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.to_string(),
        },
    })
    .unwrap_or_else(|e| panic!("play minor {card_id} failed: {e}"));
}

fn field_count(g: &Game, player: usize) -> usize {
    g.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

fn apply_interactive(g: &mut Game, action: Action) -> Transition {
    g.apply_with_decisions(action)
        .expect("apply_with_decisions")
}

fn resolve_plow(g: &mut Game, site_indices: Vec<usize>) -> Transition {
    g.resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })
        .expect("resolve_pending_and_resume")
}

fn ensure_round_card_revealed(g: &mut Game, card: RoundCard) {
    if !g.public.revealed.contains(&card) {
        g.public.revealed.push(card);
    }
}

// ---------------------------------------------------------------------------
// 1. Registry & Card Definitions
// ---------------------------------------------------------------------------

#[test]
fn target_cards_are_registered_with_printed_definitions() {
    let registry = build_default_registry().expect("default registry builds");
    for id in ["A017", "B020", "D017"] {
        assert!(registry.card_id(id).is_some(), "{id} must be registered");
    }

    let all = all_band_cards();

    let a017 = all.iter().find(|c| c.id == "A017").expect("A017");
    assert_eq!(a017.kind, CardKind::MinorImprovement);
    assert_eq!(a017.cost, vec![(Good::Wood, 1)]);
    assert_eq!(a017.points, 0);
    assert!(a017.effects.iter().any(|e| matches!(
        e,
        CardEffect::PlowField {
            trigger: PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated,
            amount: 1,
            optional: true,
            once_per_game: true,
            cost: None,
        }
    )));

    let b020 = all.iter().find(|c| c.id == "B020").expect("B020");
    assert_eq!(b020.kind, CardKind::MinorImprovement);
    assert_eq!(b020.cost, vec![(Good::Wood, 3)]);
    assert_eq!(b020.points, 0);
    assert!(b020.effects.iter().any(|e| matches!(
        e,
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(ref offsets),
            payloads: ref p,
            ..
        } if offsets == &[7, 8, 9] && p == &[RoundSpacePayload::FieldTile]
    )));

    let d017 = all.iter().find(|c| c.id == "D017").expect("D017");
    assert_eq!(d017.kind, CardKind::MinorImprovement);
    assert_eq!(d017.cost, vec![(Good::Wood, 1)]);
    assert_eq!(d017.points, 0);
    assert!(d017.effects.iter().any(|e| matches!(
        e,
        CardEffect::PlowField {
            trigger: PlowFieldTrigger::BeforeUnconditionalSow,
            amount: 1,
            optional: true,
            once_per_game: false,
            cost: Some((Good::Food, 3)),
        }
    )));
}

// ---------------------------------------------------------------------------
// 2. A017 (開墾鋤 / Reclamation Plow)
// ---------------------------------------------------------------------------

#[test]
fn a017_triggers_once_after_accommodating_all_accumulated_animals() {
    let mut g = new_game_with_hand(&["A017"], 2);
    g.public.players[0].supply.wood = 5;
    play_minor(&mut g, "A017");
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;

    // Reveal SheepMarket with 1 accumulated sheep; player 0 accommodates it as pet.
    ensure_round_card_revealed(&mut g, RoundCard::SheepMarket);
    g.public.animal_accumulations.insert(Space::SheepMarket, 1);

    let before_fields = field_count(&g, 0);
    let tr = apply_interactive(
        &mut g,
        Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        },
    );
    assert!(
        matches!(tr, Transition::Paused(_)),
        "A017 must pause for optional plow"
    );
    let valid_sites = match &g.pending().expect("pending").kind {
        PendingKind::PlowFields {
            amount,
            cost,
            valid_sites,
            ..
        } => {
            assert_eq!(*amount, 1);
            assert_eq!(*cost, None);
            valid_sites.clone()
        }
        other => panic!("expected PlowFields, got {other:?}"),
    };
    assert!(!valid_sites.is_empty());

    // Save/load roundtrip while paused.
    let saved = serde_json::to_string(&g).expect("serialize paused A017 game");
    let mut g_loaded: Game = serde_json::from_str(&saved).expect("deserialize paused A017 game");
    assert_eq!(g.state_hash(), g_loaded.state_hash());

    let done = resolve_plow(&mut g, vec![0]);
    let done_loaded = resolve_plow(&mut g_loaded, vec![0]);
    assert_eq!(done, Transition::Completed);
    assert_eq!(done_loaded, Transition::Completed);
    assert_eq!(field_count(&g, 0), before_fields + 1);
    assert_eq!(g.state_hash(), g_loaded.state_hash());

    // Second accommodation from PigMarket must NOT refire (once per game).
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.players[0].farm[2].stable = true;
    ensure_round_card_revealed(&mut g, RoundCard::PigMarket);
    g.public.animal_accumulations.insert(Space::PigMarket, 1);
    g.public.used.remove(&Space::PigMarket);
    let fields_before_second = field_count(&g, 0);
    let tr2 = apply_interactive(
        &mut g,
        Action {
            space: Space::PigMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![],
                to_stables: vec![2],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        },
    );
    assert_eq!(
        tr2,
        Transition::Completed,
        "A017 is once per game and must not refire"
    );
    assert_eq!(field_count(&g, 0), fields_before_second);
}

#[test]
fn a017_declining_still_consumes_once_per_game_trigger() {
    let mut g = new_game_with_hand(&["A017"], 2);
    g.public.players[0].supply.wood = 5;
    play_minor(&mut g, "A017");
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;

    ensure_round_card_revealed(&mut g, RoundCard::SheepMarket);
    g.public.animal_accumulations.insert(Space::SheepMarket, 1);
    let tr = apply_interactive(
        &mut g,
        Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        },
    );
    assert!(matches!(tr, Transition::Paused(_)));
    let before_fields = field_count(&g, 0);
    let done = resolve_plow(&mut g, vec![]);
    assert_eq!(done, Transition::Completed);
    assert_eq!(field_count(&g, 0), before_fields);

    // Next accommodation must not re-trigger A017.
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.players[0].farm[2].stable = true;
    ensure_round_card_revealed(&mut g, RoundCard::PigMarket);
    g.public.animal_accumulations.insert(Space::PigMarket, 1);
    let tr2 = apply_interactive(
        &mut g,
        Action {
            space: Space::PigMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![],
                to_stables: vec![2],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        },
    );
    assert_eq!(
        tr2,
        Transition::Completed,
        "declining A017 consumes its next-time trigger"
    );
}

#[test]
fn a017_ignores_discarded_animals_and_still_fires_on_later_full_accommodation() {
    let mut g = new_game_with_hand(&["A017"], 2);
    g.public.players[0].supply.wood = 5;
    play_minor(&mut g, "A017");
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;

    // 1) Discarding 1 sheep on SheepMarket does not accommodate all animals -> no trigger,
    //    and does NOT consume the once-per-game trigger.
    ensure_round_card_revealed(&mut g, RoundCard::SheepMarket);
    g.public.animal_accumulations.insert(Space::SheepMarket, 2);
    let tr_partial = apply_interactive(
        &mut g,
        Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 1,
                to_cards: vec![],
            }),
        },
    );
    assert_eq!(
        tr_partial,
        Transition::Completed,
        "partial accommodation with discard must not trigger A017"
    );

    // 2) Subsequent full accommodation on PigMarket MUST still trigger A017.
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.players[0].farm[2].stable = true;
    ensure_round_card_revealed(&mut g, RoundCard::PigMarket);
    g.public.animal_accumulations.insert(Space::PigMarket, 1);
    let tr_full = apply_interactive(
        &mut g,
        Action {
            space: Space::PigMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![],
                to_stables: vec![2],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        },
    );
    assert!(
        matches!(tr_full, Transition::Paused(_)),
        "A017 must still trigger on the first full accommodation after a discarded attempt"
    );
}

// ---------------------------------------------------------------------------
// 3. B020 (鎖状農具 / Chain Float)
// ---------------------------------------------------------------------------

#[test]
fn b020_schedules_and_plows_fields_at_plus_7_8_9_rounds() {
    let mut g = new_game_with_hand(&["B020"], 2);
    g.public.players[0].supply.wood = 5;
    let before = field_count(&g, 0);
    play_minor(&mut g, "B020");

    // Verify scheduled deliveries on rounds 9, 10, 11.
    let rounds: Vec<u8> = g.public.players[0]
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| {
            entries
                .iter()
                .any(|d| d.card_id == "B020" && d.payload == RoundSpacePayload::FieldTile)
        })
        .map(|(r, _)| *r)
        .collect();
    assert_eq!(rounds, vec![9, 10, 11]);

    // Save/load roundtrip preserves scheduled FieldTile deliveries.
    let saved = serde_json::to_string(&g).expect("serialize B020 game");
    let mut g_loaded: Game = serde_json::from_str(&saved).expect("deserialize B020 game");
    assert_eq!(g.state_hash(), g_loaded.state_hash());

    while g.public.round < 8 {
        g.start_round().expect("advance to round 8");
        g_loaded.start_round().expect("advance loaded to round 8");
    }
    assert_eq!(field_count(&g, 0), before, "no field plowed before round 9");

    // Rounds 9, 10, 11 keep their action-bearing B020 reservation queued for
    // the owner's RoundSpace choice at round_boundary (#2610).
    for expected_round in [9u8, 10, 11] {
        g.start_round().expect("advance round");
        g_loaded.start_round().expect("advance loaded round");
        assert_eq!(field_count(&g, 0), before);
        assert!(
            g.public.players[0]
                .round_space_deliveries
                .get(&expected_round)
                .is_some_and(|entries| entries
                    .iter()
                    .any(|d| d.card_id == "B020" && d.payload == RoundSpacePayload::FieldTile)),
            "round {expected_round} keeps B020 FieldTile reservation queued"
        );
        assert_eq!(g.state_hash(), g_loaded.state_hash());
        // Clear the deferred round-boundary B020 choice before advancing to
        // verify the remaining queued rounds.
        g.pending = None;
        g_loaded.pending = None;
    }
}

#[test]
fn b020_drops_rounds_past_14_and_is_safe_when_farm_full() {
    // Played in round 7 -> 7+7=14 only (15, 16 dropped).
    let mut g = new_game_with_hand(&["B020"], 7);
    g.public.players[0].supply.wood = 5;
    play_minor(&mut g, "B020");
    let rounds: Vec<u8> = g.public.players[0]
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|d| d.card_id == "B020"))
        .map(|(r, _)| *r)
        .collect();
    assert_eq!(rounds, vec![14]);

    // Fill all empty cells so no legal plow site exists at round 14.
    for cell in &mut g.public.players[0].farm {
        if matches!(cell.tile, Tile::Empty) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    let full_fields = field_count(&g, 0);
    while g.public.round < 14 {
        g.start_round()
            .expect("advance to round 14 without error on full farm");
    }
    assert_eq!(field_count(&g, 0), full_fields);
}

// ---------------------------------------------------------------------------
// 4. D017 (ドリル鍬 / Drill Harrow)
// ---------------------------------------------------------------------------

#[test]
fn d017_offers_optional_plow_for_3_food_before_unconditional_sow() {
    let mut g = new_game_with_hand(&["D017"], 2);
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.food = 6;
    g.public.players[0].supply.grain = 2;
    // Give player 0 one empty field at cell 2 so GrainUtilization Sow is legal.
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    play_minor(&mut g, "D017");
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;

    ensure_round_card_revealed(&mut g, RoundCard::GrainUtilization);

    let food_before = g.public.players[0].supply.food;
    let fields_before = field_count(&g, 0);
    let tr = apply_interactive(
        &mut g,
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        },
    );
    assert!(
        matches!(tr, Transition::Paused(_)),
        "D017 must pause before unconditional Sow"
    );
    match &g.pending().expect("pending").kind {
        PendingKind::PlowFields {
            amount,
            cost,
            valid_sites,
            ..
        } => {
            assert_eq!(*amount, 1);
            assert_eq!(*cost, Some((Good::Food, 3)));
            assert!(!valid_sites.is_empty());
        }
        other => panic!("expected PlowFields, got {other:?}"),
    }

    // Save/load roundtrip while paused before Sow.
    let saved = serde_json::to_string(&g).expect("serialize paused D017 game");
    let mut g_loaded: Game = serde_json::from_str(&saved).expect("deserialize paused D017 game");
    assert_eq!(g.state_hash(), g_loaded.state_hash());

    // Accept: pays 3 food, plows 1 field, then completes Sow.
    let done = resolve_plow(&mut g, vec![0]);
    let done_loaded = resolve_plow(&mut g_loaded, vec![0]);
    assert_eq!(done, Transition::Completed);
    assert_eq!(done_loaded, Transition::Completed);
    assert_eq!(g.public.players[0].supply.food, food_before - 3);
    assert_eq!(field_count(&g, 0), fields_before + 1);
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        },
        "Sow must still execute after D017 plow"
    );
    assert_eq!(g.state_hash(), g_loaded.state_hash());
}

#[test]
fn d017_decline_pays_nothing_and_is_repeatable() {
    let mut g = new_game_with_hand(&["D017"], 2);
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.food = 6;
    g.public.players[0].supply.grain = 3;
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    play_minor(&mut g, "D017");
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;

    ensure_round_card_revealed(&mut g, RoundCard::GrainUtilization);
    let food_before = g.public.players[0].supply.food;
    let fields_before = field_count(&g, 0);

    // First Sow: decline D017.
    let tr1 = apply_interactive(
        &mut g,
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        },
    );
    assert!(matches!(tr1, Transition::Paused(_)));
    let done1 = resolve_plow(&mut g, vec![]);
    assert_eq!(done1, Transition::Completed);
    assert_eq!(
        g.public.players[0].supply.food, food_before,
        "declining pays 0 food"
    );
    assert_eq!(
        field_count(&g, 0),
        fields_before,
        "declining plows 0 fields"
    );

    // Second Sow (repeatable): accept D017.
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.used.remove(&Space::GrainUtilization);
    let tr2 = apply_interactive(
        &mut g,
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 3,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        },
    );
    assert!(
        matches!(tr2, Transition::Paused(_)),
        "D017 must be repeatable"
    );
    let done2 = resolve_plow(&mut g, vec![0]);
    assert_eq!(done2, Transition::Completed);
    assert_eq!(g.public.players[0].supply.food, food_before - 3);
    assert_eq!(field_count(&g, 0), fields_before + 1);
}

#[test]
fn d017_ignores_bake_only_and_insufficient_food_and_handles_cultivation() {
    let mut g = new_game_with_hand(&["D017"], 2);
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.food = 2; // < 3 food
    g.public.players[0].supply.grain = 3;
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    play_minor(&mut g, "D017");
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    ensure_round_card_revealed(&mut g, RoundCard::GrainUtilization);

    // 1) Insufficient food (< 3) does NOT pause.
    let tr_poor = apply_interactive(
        &mut g,
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        },
    );
    assert_eq!(
        tr_poor,
        Transition::Completed,
        "D017 must not fire with < 3 food"
    );

    // 2) Bake-only on GrainUtilization (plantings empty) does NOT pause even with >= 3 food.
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.players[0].supply.food = 6;
    g.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    g.public.used.remove(&Space::GrainUtilization);
    let tr_bake_only = apply_interactive(
        &mut g,
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        },
    );
    assert_eq!(
        tr_bake_only,
        Transition::Completed,
        "bake-only GrainUtilization must not trigger D017"
    );

    // 3) Cultivation (headless `apply`) with planned plow must not collide with
    //    Detail::Cultivate's plow cell.
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.players[0].supply.food = 6;
    g.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    ensure_round_card_revealed(&mut g, RoundCard::Cultivation);
    let before_cult = field_count(&g, 0);
    g.apply(Action {
        space: Space::Cultivation,
        detail: Detail::Cultivate {
            plow: Some(4),
            plantings: vec![Plant {
                cell: 3,
                crop: Crop::Grain,
                extra: false,
            }],
        },
    })
    .expect("headless Cultivation with D017 must not collide with planned plow cell");
    assert!(field_count(&g, 0) > before_cult);
    assert!(matches!(
        g.public.players[0].farm[4].tile,
        Tile::Field { .. }
    ));
}

// ---------------------------------------------------------------------------
// 5. Generic CardEffect::PlowField Foundation (OnPlay & AfterWorkerSpaces)
// ---------------------------------------------------------------------------

#[test]
fn generic_plow_field_on_play_and_after_worker_spaces_work() {
    let synthetic_on_play = CardDefinition {
        id: "TEST_PF_ONPLAY".to_string(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PlowField {
            trigger: PlowFieldTrigger::OnPlay,
            amount: 1,
            optional: false,
            once_per_game: false,
            cost: None,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    let synthetic_after_space = CardDefinition {
        id: "TEST_PF_SPACE".to_string(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PlowField {
            trigger: PlowFieldTrigger::AfterWorkerSpaces {
                spaces: vec![Space::DayLaborer],
            },
            amount: 1,
            optional: true,
            once_per_game: false,
            cost: Some((Good::Food, 1)),
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };

    let mut g = new_game_with_cards(
        vec![synthetic_on_play, synthetic_after_space],
        &["TEST_PF_ONPLAY", "TEST_PF_SPACE"],
        2,
    );
    g.public.players[0].supply.food = 5;

    // 1) Non-optional OnPlay auto-plows 1 field immediately.
    let before = field_count(&g, 0);
    play_minor(&mut g, "TEST_PF_ONPLAY");
    assert_eq!(field_count(&g, 0), before + 1);

    // 2) Play TEST_PF_SPACE, then use Forest (non-matching) -> no pause.
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.used.remove(&Space::MeetingPlace);
    play_minor(&mut g, "TEST_PF_SPACE");
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    let tr_forest = apply_interactive(
        &mut g,
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
    );
    assert_eq!(tr_forest, Transition::Completed);

    // 3) Use DayLaborer (matching) -> pauses for optional plow costing 1 food.
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    let tr_dl = apply_interactive(
        &mut g,
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
    );
    assert!(matches!(tr_dl, Transition::Paused(_)));
    let food_after_dl = g.public.players[0].supply.food;
    let fields_before_dl = field_count(&g, 0);
    let done = resolve_plow(&mut g, vec![0]);
    assert_eq!(done, Transition::Completed);
    assert_eq!(g.public.players[0].supply.food, food_after_dl - 1);
    assert_eq!(field_count(&g, 0), fields_before_dl + 1);
}
