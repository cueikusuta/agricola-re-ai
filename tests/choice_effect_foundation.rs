//! Integration and scenario tests for the unified `other.kind: choice`
//! foundation (`CardEffect::AfterWorkerChoice`, `CardEffect::OnPlayChoice`,
//! `WorkerChoiceOption` round bounds, `WorkerChoiceReward::Bundle`, and
//! `ChainStep::OnPlay`) applied to A114 季節労働者 and B167 厩舎長.

use agricola_re_ai::card_events::{dispatch_after_worker, dispatch_play};
use agricola_re_ai::cards::{card_set_for_game, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{pasture_border, Animal, Cell, Game, Pasture, Player, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::policy::apply_for_ai;
use agricola_re_ai::Config;

/// Move `card_id` from wherever it currently lives (any hand, played_cards, or
/// undealt) into `target_player`'s hand or played_cards without breaking the
/// global card-conservation invariant checked by `Game::validate()`.
fn place_card_conserving(game: &mut Game, target_player: usize, card_id: &str, as_played: bool) {
    for h in &mut game.cards.hands {
        h.retain(|id| id != card_id);
    }
    for p in &mut game.public.players {
        p.played_cards.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    if as_played {
        game.public.players[target_player]
            .played_cards
            .push(card_id.to_owned());
    } else {
        game.cards.hands[target_player].push(card_id.to_owned());
    }
}

/// Add a 1-cell fenced pasture on an empty farm cell (e.g. cell 2 or 3, away
/// from the starting rooms at cells 0 and 5) with valid fence borders.
fn add_single_pasture(p: &mut Player, id: u8, cell: usize, animal: Option<Animal>, quantity: u32) {
    p.farm[cell] = Cell {
        tile: Tile::Pasture { id },
        stable: false,
        stable_animal: None,
        clay_tokens: 0,
        wood_on_room: 0,
        field_stones: 0,
        stable_extra: 0,
    };
    p.fences.extend(pasture_border(&[cell]));
    p.pastures.push(Pasture {
        id,
        cells: vec![cell],
        animal,
        quantity,
    });
}

/// Advance `game.public.round` to `target_round` while keeping
/// `game.public.revealed` synchronized so `Game::validate()` stays green.
fn set_round_valid(game: &mut Game, target_round: u8) {
    assert!((1..=14).contains(&target_round));
    while game.public.revealed.len() < target_round as usize {
        let next_space = game.hidden_round_deck.remove(0);
        game.public.revealed.push(next_space);
    }
    game.public.round = target_round;
}

fn game_with_cards(players: usize, active_hand: &[&str], active_played: &[&str]) -> (Game, usize) {
    let cfg = Config {
        players,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let set: CardSet = card_set_for_game(players, true);
    let mut game = Game::with_cards(cfg, set).expect("game_with_cards");
    let actor = game.public.active_player;
    for &cid in active_hand {
        place_card_conserving(&mut game, actor, cid, false);
    }
    for &cid in active_played {
        place_card_conserving(&mut game, actor, cid, true);
    }
    game.public.players[actor].supply.food = 10;
    (game, actor)
}

fn stamp_pending(game: &mut Game) {
    let hash = game.state_hash();
    if let Some(p) = game.pending.as_mut() {
        p.state_hash_before = hash;
    }
}

fn dispatch_after_worker_on(game: &mut Game, actor: usize, space: Space) -> Transition {
    dispatch_after_worker(
        &game.card_set,
        actor,
        space,
        None,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        game.public.start_player,
        &game.public.used,
        &mut game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
        &mut game.public.well_food_schedule,
    )
    .expect("dispatch_after_worker must succeed")
}

fn check_replay_and_save(game: &Game) {
    game.validate().expect("game state must be valid");
    let replay = Game::replay_with_cards(
        game.config.clone(),
        (*game.card_set).clone(),
        &game.log.events,
    )
    .expect("replay must succeed");
    assert_eq!(
        replay.state_hash(),
        game.state_hash(),
        "replay state_hash must match live state_hash"
    );
    let saved = game.save_json().expect("save_json");
    let restored = Game::load_json(&saved).expect("load_json");
    assert_eq!(
        restored.state_hash(),
        game.state_hash(),
        "save/load state_hash must match live state_hash"
    );
}

#[test]
fn a114_before_round_6_auto_grants_grain_without_pausing() {
    let (mut game, actor) = game_with_cards(2, &[], &["A114"]);
    set_round_valid(&mut game, 5);
    let food_before = game.public.players[actor].supply.food;
    let grain_before = game.public.players[actor].supply.grain;
    let veg_before = game.public.players[actor].supply.vegetable;

    game.apply_with_harvest_policy(
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("DayLaborer in round 5 should auto-resolve without pausing");
    assert!(!game.has_pending());
    assert_eq!(game.public.players[actor].supply.food, food_before + 2);
    assert_eq!(game.public.players[actor].supply.grain, grain_before + 1);
    assert_eq!(game.public.players[actor].supply.vegetable, veg_before);
}

#[test]
fn a114_from_round_6_offers_grain_or_vegetable_and_rejects_decline() {
    let (mut game, actor) = game_with_cards(2, &[], &["A114"]);
    set_round_valid(&mut game, 6);
    let grain_before = game.public.players[actor].supply.grain;
    let veg_before = game.public.players[actor].supply.vegetable;

    let tr = dispatch_after_worker_on(&mut game, actor, Space::DayLaborer);
    let pending = match tr {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("A114 in round 6 must pause for grain/vegetable choice"),
    };
    assert!(matches!(pending.kind, PendingKind::Custom { .. }));
    assert_eq!(
        pending.context.get("type").and_then(|v| v.as_str()),
        Some("effect_choice")
    );
    assert_eq!(
        pending.context.get("optional").and_then(|v| v.as_bool()),
        Some(false)
    );
    stamp_pending(&mut game);

    // Mandatory choice: declining must fail and keep decision pending.
    let err = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "decline": true }),
        })
        .unwrap_err();
    assert!(
        err.contains("cannot decline"),
        "expected mandatory decline rejection, got: {err}"
    );
    assert!(game.has_pending(), "rejected decline must keep pending");

    // Branch 1: choose option 1 (vegetable 1).
    let mut g_veg = game.clone();
    let res_veg = g_veg
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "option": 1 }),
        })
        .expect("choosing vegetable must succeed");
    assert_eq!(res_veg, Transition::Completed);
    assert_eq!(g_veg.public.players[actor].supply.grain, grain_before);
    assert_eq!(g_veg.public.players[actor].supply.vegetable, veg_before + 1);
    g_veg
        .validate()
        .expect("valid state after vegetable choice");

    // Branch 2: choose option 0 (grain 1).
    let res_grain = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "option": 0 }),
        })
        .expect("choosing grain must succeed");
    assert_eq!(res_grain, Transition::Completed);
    assert_eq!(game.public.players[actor].supply.grain, grain_before + 1);
    assert_eq!(game.public.players[actor].supply.vegetable, veg_before);
    game.validate().expect("valid state after grain choice");
}

#[test]
fn a114_not_triggered_on_other_spaces_and_ai_auto_resolves() {
    let (mut game, actor) = game_with_cards(2, &[], &["A114"]);
    set_round_valid(&mut game, 6);
    let grain_before = game.public.players[actor].supply.grain;
    let veg_before = game.public.players[actor].supply.vegetable;

    // Non-DayLaborer space: must not trigger.
    game.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("Forest should succeed");
    assert!(!game.has_pending());
    assert_eq!(game.public.players[actor].supply.grain, grain_before);
    assert_eq!(game.public.players[actor].supply.vegetable, veg_before);

    // AI auto-resolution on DayLaborer in round 6.
    let (mut game_ai, ai_actor) = game_with_cards(2, &[], &["A114"]);
    set_round_valid(&mut game_ai, 6);
    apply_for_ai(
        &mut game_ai,
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("AI should auto-resolve A114 choice in round 6");
    let gained_crop = (game_ai.public.players[ai_actor].supply.grain - grain_before)
        + (game_ai.public.players[ai_actor].supply.vegetable - veg_before);
    assert_eq!(gained_crop, 1, "AI must take exactly 1 grain or vegetable");
}

#[test]
fn b167_requires_four_players() {
    let (mut game, _actor) = game_with_cards(3, &["B167"], &[]);
    let err = game
        .apply_with_harvest_policy(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B167".to_owned(),
                },
            },
            &SimpleHarvestDetails,
        )
        .unwrap_err();
    assert!(
        err.contains("cannot pay") || err.contains("prerequisite") || err.contains("unknown"),
        "B167 must not be playable in a 3-player game, got: {err}"
    );
}

#[test]
fn b167_accept_and_decline_when_all_three_animals_fit() {
    let (mut game, actor) = game_with_cards(4, &[], &["B167"]);
    // Give actor capacity for all 3 distinct species (keeping starting rooms at 0 and 5):
    // - 1 empty pasture (cell 2, capacity 2)
    // - 1 unfenced stable (cell 4, capacity 1)
    // - 1 free pet slot in house (capacity 1)
    {
        let p = &mut game.public.players[actor];
        add_single_pasture(p, 0, 2, None, 0);
        p.farm[4] = Cell {
            tile: Tile::Empty,
            stable: true,
            stable_animal: None,
            clay_tokens: 0,
            wood_on_room: 0,
            field_stones: 0,
            stable_extra: 0,
        };
        p.pet = None;
        p.supply.food = 5;
    }

    dispatch_play(
        &game.card_set,
        actor,
        "B167",
        0,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        &game.public.used,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &game.card_use_limits,
        &mut game.pending,
        false,
    )
    .expect("dispatch_play B167");
    let pending = game
        .pending
        .as_ref()
        .expect("B167 must pause when affordable and all 3 fit");
    assert_eq!(
        pending.context.get("type").and_then(|v| v.as_str()),
        Some("effect_choice")
    );
    assert_eq!(
        pending.context.get("optional").and_then(|v| v.as_bool()),
        Some(true)
    );
    stamp_pending(&mut game);

    // Branch 1: accept (option 0) -> pay 2 food, gain 1 sheep + 1 boar + 1 cattle.
    let mut g_accept = game.clone();
    let res = g_accept
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "option": 0 }),
        })
        .expect("accepting B167 must succeed");
    assert_eq!(res, Transition::Completed);
    assert_eq!(g_accept.public.players[actor].supply.food, 3);
    assert_eq!(
        g_accept.public.players[actor].animal_count(Animal::Sheep),
        1
    );
    assert_eq!(g_accept.public.players[actor].animal_count(Animal::Boar), 1);
    assert_eq!(
        g_accept.public.players[actor].animal_count(Animal::Cattle),
        1
    );
    g_accept
        .validate()
        .expect("valid state after accepting B167");

    // Branch 2: decline -> pay 0 food, gain 0 animals.
    let res_dec = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "decline": true }),
        })
        .expect("declining B167 must succeed");
    assert_eq!(res_dec, Transition::Completed);
    assert_eq!(game.public.players[actor].supply.food, 5);
    assert_eq!(game.public.players[actor].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[actor].animal_count(Animal::Boar), 0);
    assert_eq!(game.public.players[actor].animal_count(Animal::Cattle), 0);
    game.validate().expect("valid state after declining B167");
}

#[test]
fn b167_skips_choice_when_insufficient_capacity_or_food() {
    // Case A: only 2 slots (1 empty pasture + 1 pet slot, no unfenced stable) -> cannot fit 3 species.
    let (mut g_no_cap, actor) = game_with_cards(4, &["B167"], &[]);
    {
        let p = &mut g_no_cap.public.players[actor];
        add_single_pasture(p, 0, 2, None, 0);
        p.pet = None;
        p.supply.food = 5;
    }
    g_no_cap
        .apply_with_harvest_policy(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B167".to_owned(),
                },
            },
            &SimpleHarvestDetails,
        )
        .expect("playing B167 without capacity should complete cleanly without pausing");
    assert!(!g_no_cap.has_pending());
    assert_eq!(g_no_cap.public.players[actor].supply.food, 5);
    assert_eq!(
        g_no_cap.public.players[actor].animal_count(Animal::Sheep),
        0
    );
    assert_eq!(g_no_cap.public.players[actor].animal_count(Animal::Boar), 0);
    assert_eq!(
        g_no_cap.public.players[actor].animal_count(Animal::Cattle),
        0
    );

    // Case B: has capacity for all 3, but only 1 food (< 2 required).
    let (mut g_no_food, actor2) = game_with_cards(4, &["B167"], &[]);
    {
        let p = &mut g_no_food.public.players[actor2];
        add_single_pasture(p, 0, 2, None, 0);
        p.farm[4] = Cell {
            tile: Tile::Empty,
            stable: true,
            stable_animal: None,
            clay_tokens: 0,
            wood_on_room: 0,
            field_stones: 0,
            stable_extra: 0,
        };
        p.pet = None;
        p.supply.food = 1;
    }
    g_no_food
        .apply_with_harvest_policy(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B167".to_owned(),
                },
            },
            &SimpleHarvestDetails,
        )
        .expect("playing B167 with 1 food should complete cleanly without pausing");
    assert!(!g_no_food.has_pending());
    assert_eq!(g_no_food.public.players[actor2].supply.food, 1);
    assert_eq!(
        g_no_food.public.players[actor2].animal_count(Animal::Sheep),
        0
    );
}

#[test]
fn b167_ai_auto_resolves_and_reuses_existing_species_pasture() {
    // Existing sheep pasture (cap 2, holds 1 sheep) + 1 empty pasture + 1 pet slot:
    // total 3 distinct species fit ONLY because sheep joins the existing sheep pasture!
    let (mut game, actor) = game_with_cards(4, &["B167"], &[]);
    {
        let p = &mut game.public.players[actor];
        add_single_pasture(p, 0, 2, None, 0);
        add_single_pasture(p, 1, 3, Some(Animal::Sheep), 1);
        p.pet = None;
        p.supply.food = 5;
    }

    apply_for_ai(
        &mut game,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B167".to_owned(),
            },
        },
        &SimpleHarvestDetails,
    )
    .expect("AI should auto-resolve B167 and fit all 3 animals");
    assert_eq!(game.public.players[actor].supply.food, 3);
    assert_eq!(game.public.players[actor].animal_count(Animal::Sheep), 2);
    assert_eq!(game.public.players[actor].animal_count(Animal::Boar), 1);
    assert_eq!(game.public.players[actor].animal_count(Animal::Cattle), 1);
    game.validate().expect("valid state after AI B167");
}

#[test]
fn a114_replay_and_save_hash_preserved() {
    // Find a deterministic seed where the starting player is dealt A114 naturally
    // so replay from initial Game::with_cards reproduces every event identically.
    let set = card_set_for_game(2, true);
    let mut found = None;
    for seed in 1u64..500 {
        let cfg = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        let game = Game::with_cards(cfg, set.clone()).expect("game");
        let actor = game.public.active_player;
        if game.cards.hands[actor].contains(&"A114".to_owned()) {
            found = Some((game, actor));
            break;
        }
    }
    let (mut game, actor) = found.expect("some seed in 1..500 deals A114 to starting player");

    game.apply_with_harvest_policy(
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A114".to_owned(),
            },
        },
        &SimpleHarvestDetails,
    )
    .expect("play A114");
    game.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("other player Forest");
    game.apply_with_harvest_policy(
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("actor DayLaborer in R1");
    assert_eq!(game.public.players[actor].supply.grain, 1);
    check_replay_and_save(&game);
}
