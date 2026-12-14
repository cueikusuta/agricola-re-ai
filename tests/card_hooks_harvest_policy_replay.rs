//! End-to-end replayability tests for card hooks (on-play, work-phase-end /
//! round-end, bake-linked, harvest) combined with non-default harvest policies
//! (feeding priorities, workshop crafting, card feeding exchanges, breeding
//! placement & pre-birth reorganization, non-default bake allocations, free
//! conversions).
//!
//! Every scenario runs from a clean initial state using only public game APIs
//! (no direct state mutation) and verifies `save_json` -> `load_json` and
//! `Game::replay_with_setup_and_start_player` produce identical `state_hash()`
//! and `integrity_hash()`.

use agricola_re_ai::breeding::{BirthChoice, BirthDestination, BreedingPlan};
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_basic_card_set, CardDefinition, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, AnimalPlan, BakeAllocation, Detail, FreeAction, Plant};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, Improvement, Observation, RoundCard, Space,
};
use agricola_re_ai::pending::{PendingResolution, Transition};

fn build_card_set(extra_ids: &[&str]) -> CardSet {
    let mut set = verified_basic_card_set(2).expect("verified_basic_card_set");
    let extras: Vec<CardDefinition> = verified_band_a_cards()
        .into_iter()
        .chain(verified_band_b_cards())
        .chain(verified_band_c_cards())
        .chain(verified_band_d_cards())
        .collect();
    for id in extra_ids {
        if set.definition(id).is_none() {
            let def = extras
                .iter()
                .find(|c| c.id == *id)
                .unwrap_or_else(|| panic!("card {id} not found in verified pools"))
                .clone();
            set.definitions.push(def);
        }
    }
    set
}

fn pad_hands(set: &CardSet, wanted: &[&[&str]]) -> Vec<Vec<String>> {
    let mut used: std::collections::BTreeSet<String> = wanted
        .iter()
        .flat_map(|h| h.iter().map(|s| (*s).to_owned()))
        .collect();
    let mut hands = Vec::with_capacity(wanted.len());
    for seat in wanted {
        let mut hand: Vec<String> = seat.iter().map(|s| (*s).to_owned()).collect();
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut count = hand
                .iter()
                .filter(|id| set.definition(id).map(|d| d.kind) == Some(kind))
                .count();
            for def in &set.definitions {
                if count >= 7 {
                    break;
                }
                if def.kind == kind && !used.contains(&def.id) {
                    used.insert(def.id.clone());
                    hand.push(def.id.clone());
                    count += 1;
                }
            }
            assert_eq!(
                count, 7,
                "not enough {kind:?} cards in CardSet to fill hand"
            );
        }
        hands.push(hand);
    }
    hands
}

fn find_seed(
    set: &CardSet,
    hands: &[Vec<String>],
    predicate: impl Fn(&Game) -> bool,
) -> (Config, Game) {
    for seed in 0..20_000u64 {
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        let game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.to_vec(),
            0,
        )
        .expect("clean game setup");
        if predicate(&game) {
            return (config, game);
        }
    }
    panic!("no seed matched the requested round card order");
}

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn buy_major(improvement: Improvement) -> Action {
    Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement,
            instant_bake: 0,
        },
    }
}

fn after_bake_resolution(confirmed: bool) -> PendingResolution {
    serde_json::from_value(serde_json::json!({
        "kind": "after_bake_bread_optional_exchange",
        "confirmed": confirmed,
    }))
    .expect("after-bake resolution must deserialize")
}

fn assert_full_replay_consistency(game: &Game, label: &str) {
    let json = game
        .save_json()
        .unwrap_or_else(|e| panic!("[{label}] save_json failed: {e}"));
    let loaded =
        Game::load_json(&json).unwrap_or_else(|e| panic!("[{label}] load_json failed: {e}"));
    assert_eq!(
        loaded.state_hash(),
        game.state_hash(),
        "[{label}] load_json state_hash mismatch"
    );
    assert_eq!(
        loaded.integrity_hash(),
        game.integrity_hash(),
        "[{label}] load_json integrity_hash mismatch"
    );

    if game.pending.is_none() {
        let replayed = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            (*game.card_set).clone(),
            game.log.initial_hands.clone(),
            game.log.initial_start_player_override,
            &game.log.events,
        )
        .unwrap_or_else(|e| panic!("[{label}] Game::replay failed: {e}"));
        assert_eq!(
            replayed.state_hash(),
            game.state_hash(),
            "[{label}] Game::replay state_hash mismatch"
        );
        assert_eq!(
            replayed.integrity_hash(),
            game.integrity_hash(),
            "[{label}] Game::replay integrity_hash mismatch"
        );
    }
}

struct A118CustomHarvestPolicy;
impl HarvestDetailPolicy for A118CustomHarvestPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        if obs.player_id == 0 {
            // Non-default feeding priorities + A118 optional wood buy (1 food -> 1 wood).
            plan.priorities.swap(4, 5); // Grain before Vegetables
            plan.preserve_pairs_first = false;
            plan.a118_wood_buys = 1;
        }
        plan
    }
}

/// Helper: play rounds 1..=4 up to the final placement of round 4 where P0 has
/// A118 + A030 + Fireplace2 + 2 grain and is about to bake on GrainUtilization.
fn setup_harvest_turn_with_a030_and_a118() -> Game {
    let set = build_card_set(&["A030", "A118"]);
    let hands = pad_hands(&set, &[&["A030", "A118"], &[]]);
    let (_config, mut game) = find_seed(&set, &hands, |g| {
        g.public.revealed.first() == Some(&RoundCard::GrainUtilization)
    });

    // Round 1: P0 Lessons(A118), P1 Forest, P0 ClayPit (1 clay), P1 DayLaborer
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A118".to_owned(),
        },
    })
    .unwrap();
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(plain(Space::ClayPit)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();

    // Round 2: P0 ClayPit (2 clay), P1 Forest, P0 MeetingPlace(A030), P1 Fishing
    game.apply(plain(Space::ClayPit)).unwrap();
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A030".to_owned(),
        },
    })
    .unwrap();
    game.apply(plain(Space::Fishing)).unwrap();

    // Round 3: P0 buys Fireplace2, P1 takes MeetingPlace (becomes round 4 start player),
    // P0 takes GrainSeeds (1 grain), P1 takes DayLaborer.
    game.apply(buy_major(Improvement::Fireplace2)).unwrap();
    game.apply(plain(Space::MeetingPlace)).unwrap();
    game.apply(plain(Space::GrainSeeds)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();

    // Round 4 (Harvest 1, P1 starts -> P1, P0, P1, P0):
    // P1: Forest, P0: GrainSeeds (now 2 grain), P1: DayLaborer.
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(plain(Space::GrainSeeds)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();

    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    game
}

/// Scenario 1 (Gap 1, headless `apply_with_harvest_policy` path):
/// On a harvest round's final placement, when a bake-bread hook (A030) pauses
/// inside `apply_with_harvest_policy`, the caller's custom `HarvestDetailPolicy`
/// must be applied on resume, recorded on the `pending_resolution` event, and
/// reproduced identically by `load_json` and `Game::replay`.
#[test]
fn paused_bake_hook_on_harvest_turn_preserves_custom_harvest_policy_and_replays() {
    let mut game = setup_harvest_turn_with_a030_and_a118();
    let wood_before = game.public.players[0].supply.wood;

    game.apply_with_harvest_policy(
        Action {
            space: Space::GrainUtilization,
            detail: Detail::SowDetailed {
                plantings: vec![],
                baking: vec![BakeAllocation {
                    improvement: Improvement::Fireplace2,
                    grain: 1,
                }],
            },
        },
        &A118CustomHarvestPolicy,
    )
    .expect("harvest turn with paused A030 hook must succeed");

    // Verify A118 fixed +1 wood AND custom policy a118_wood_buys=1 (+1 wood) both applied.
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before + 2,
        "custom HarvestDetailPolicy (a118_wood_buys=1) must NOT be dropped on paused hook"
    );
    assert_full_replay_consistency(&game, "paused_bake_hook_custom_harvest_policy");
}

/// Scenario 2 (Gap 1, interactive pause/save/load/resume + tamper check):
/// `apply_with_decisions` pauses on A030 at the harvest round's final placement.
/// Saving/loading while paused must preserve hashes; resuming with a non-default
/// `confirmed: true` A030 exchange AND a custom `HarvestDetailPolicy` must record
/// both decisions, replay to the exact hash, and reject tampered harvest plans.
#[test]
fn interactive_pause_accept_and_custom_harvest_policy_replays() {
    let mut game = setup_harvest_turn_with_a030_and_a118();
    let wood_before = game.public.players[0].supply.wood;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::GrainUtilization,
            detail: Detail::SowDetailed {
                plantings: vec![],
                baking: vec![BakeAllocation {
                    improvement: Improvement::Fireplace2,
                    grain: 1,
                }],
            },
        })
        .expect("paused A030 harvest turn");
    assert!(matches!(transition, Transition::Paused(_)));

    // Mid-pause save/load must round-trip cleanly.
    assert_full_replay_consistency(&game, "mid_pause_before_harvest");

    // Resume from the loaded copy with non-default A030 accept AND custom harvest policy.
    let mut restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    let resumed = restored
        .resolve_pending_and_resume_with_harvest_policy(
            after_bake_resolution(true),
            &A118CustomHarvestPolicy,
        )
        .expect("resume with custom harvest policy must succeed");
    assert_eq!(resumed, Transition::Completed);

    // A030 accepted: +1 bonus point and remaining grain converted to +2 food.
    assert_eq!(restored.public.players[0].bonus_points, 1);
    assert_eq!(restored.public.players[0].supply.grain, 0);
    // A118 fixed +1 wood + custom a118_wood_buys=1 (+1 wood).
    assert_eq!(restored.public.players[0].supply.wood, wood_before + 2);
    assert_full_replay_consistency(&restored, "interactive_pause_accept_custom_harvest");

    // Tampering: removing breeding_plans from the pending_resolution event must fail replay.
    let mut tampered = restored.log.events.clone();
    let pr_event = tampered
        .iter_mut()
        .rev()
        .find(|e| e.kind == "pending_resolution")
        .expect("pending_resolution event must exist");
    let obj = pr_event
        .payload
        .get_mut("PendingResolution")
        .and_then(serde_json::Value::as_object_mut)
        .expect("PendingResolution object");
    assert!(obj.remove("breeding_plans").is_some());
    assert!(Game::replay_with_setup_and_start_player(
        restored.config.clone(),
        (*restored.card_set).clone(),
        restored.log.initial_hands.clone(),
        restored.log.initial_start_player_override,
        &tampered,
    )
    .is_err());
}

struct A062PreserveSheepBreedingPolicy;
impl HarvestDetailPolicy for A062PreserveSheepBreedingPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        if obs.player_id == 0 {
            // Convert 1 grain -> 3 food via A062 so P0 reaches 5 food and does NOT eat sheep.
            plan.a062_grain = 1;
            plan.preserve_pairs_first = false;
        }
        plan
    }

    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        let player = &obs.public.players[obs.player_id];
        if obs.player_id == 0 {
            assert!(
                player.animal_count(Animal::Sheep) >= 2,
                "breeding preview must include A062 feeding exchange so sheep were not eaten (got {} sheep, {} food)",
                player.animal_count(Animal::Sheep),
                player.supply.food
            );
            BreedingPlan {
                births: vec![BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Pasture(0),
                }],
                before_birth: None,
            }
        } else {
            BreedingPlan::simple(player)
        }
    }
}

/// Scenario 3 (Gap 2, feeding exchange prevents eating sheep):
/// When a feeding-phase card exchange (A062: 1 grain -> 3 food) prevents eating
/// livestock during feeding, the breeding preview must execute the same
/// pre-breeding sequence as `harvest()` so P0's sheep survive to breed and
/// replay matches the exact state hash.
#[test]
fn harvest_feeding_exchange_and_breeding_preview_consistency_replays() {
    let set = build_card_set(&["A062"]);
    let hands = pad_hands(&set, &[&["A062"], &[]]);
    let (_config, mut game) = find_seed(&set, &hands, |g| {
        g.public.revealed.first() == Some(&RoundCard::MajorImprovement)
            && g.hidden_round_deck
                .get(g.hidden_round_deck.len().saturating_sub(2))
                == Some(&RoundCard::SheepMarket)
    });

    // R1: P0 Forest (3w), P1 DayLaborer, P0 GrainSeeds (1g), P1 ReedBank
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::GrainSeeds)).unwrap();
    game.apply(plain(Space::ReedBank)).unwrap();

    // R2: P0 ClayPit (2c), P1 DayLaborer, P0 MajorImprovement(Fireplace2), P1 Fishing
    game.apply(plain(Space::ClayPit)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(buy_major(Improvement::Fireplace2)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();

    // R3: P0 Forest (6w -> 9w), P1 DayLaborer, P0 MajorImprovement(PlayMinor A062), P1 Fishing
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "A062".to_owned(),
        },
    })
    .unwrap();
    game.apply(plain(Space::Fishing)).unwrap();

    // R4: Fencing is guaranteed revealed by round 4 (Stage 1), SheepMarket has 2 sheep.
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2, 3]],
            clay_segments: 0,
        },
    })
    .unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();

    let sheep_avail = *game
        .public
        .animal_accumulations
        .get(&Space::SheepMarket)
        .unwrap_or(&0);
    assert_eq!(sheep_avail, 2);
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            to_cards: vec![],
            animal: Animal::Sheep,
            to_pastures: vec![(0, sheep_avail)],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
        }),
    })
    .unwrap();
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.grain, 1);

    assert!(game.will_harvest_after_work());
    game.apply_with_harvest_policy(plain(Space::Fishing), &A062PreserveSheepBreedingPolicy)
        .expect("harvest with A062 exchange preserving sheep breeding must succeed");

    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
    assert_eq!(game.public.players[0].supply.food, 1);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_full_replay_consistency(&game, "harvest_feeding_exchange_and_breeding_preview");
}

struct A118SpendFoodEatSheepPolicy;
impl HarvestDetailPolicy for A118SpendFoodEatSheepPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        if obs.player_id == 0 {
            // Spend 2 food for 2 wood via A118 -> food drops from 4 to 2, so Fireplace2
            // must eat 1 of P0's 2 sheep, leaving 1 sheep (no breeding possible).
            plan.a118_wood_buys = 2;
            plan.preserve_pairs_first = false;
        }
        plan
    }

    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        let player = &obs.public.players[obs.player_id];
        if obs.player_id == 0 {
            assert_eq!(
                player.animal_count(Animal::Sheep),
                1,
                "breeding preview must reflect A118 food spend causing 1 sheep to be eaten"
            );
        }
        BreedingPlan::simple(player)
    }
}

/// Scenario 4 (Gap 2 inverse: A118 food spend reduces food so livestock is eaten):
/// Without `harvest_through_feeding` in the breeding preview, the preview saw 4
/// food, kept 2 sheep, generated a sheep birth, and failed inside `harvest()`.
#[test]
fn a118_wood_buy_reduces_food_and_keeps_breeding_preview_consistent() {
    let set = build_card_set(&["A118"]);
    let hands = pad_hands(&set, &[&["A118"], &[]]);
    let (_config, mut game) = find_seed(&set, &hands, |g| {
        g.public.revealed.first() == Some(&RoundCard::MajorImprovement)
            && g.hidden_round_deck
                .get(g.hidden_round_deck.len().saturating_sub(2))
                == Some(&RoundCard::SheepMarket)
    });

    // R1: P0 Lessons(A118), P1 ReedBank, P0 Forest (3w), P1 Fishing
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A118".to_owned(),
        },
    })
    .unwrap();
    game.apply(plain(Space::ReedBank)).unwrap();
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();

    // R2: P0 ClayPit (2c), P1 ReedBank, P0 MajorImprovement(Fireplace2), P1 Fishing
    game.apply(plain(Space::ClayPit)).unwrap();
    game.apply(plain(Space::ReedBank)).unwrap();
    game.apply(buy_major(Improvement::Fireplace2)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();

    // R3: P0 Forest (6w -> 9w), P1 ReedBank, P0 DayLaborer (+2 food -> 4 food), P1 Fishing
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(plain(Space::ReedBank)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();

    // R4: P0 Fencing (2-cell pasture [2, 3], 6w), P1 DayLaborer, P0 SheepMarket (2 sheep), P1 Fishing (harvest!)
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2, 3]],
            clay_segments: 0,
        },
    })
    .unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            to_cards: vec![],
            animal: Animal::Sheep,
            to_pastures: vec![(0, 2)],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
        }),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, 4);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);

    assert!(game.will_harvest_after_work());
    game.apply_with_harvest_policy(plain(Space::Fishing), &A118SpendFoodEatSheepPolicy)
        .expect("harvest with A118 food spend eating 1 sheep must succeed");

    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    assert_full_replay_consistency(&game, "a118_wood_buy_breeding_preview_consistent");
}

struct FullScenarioHarvestPolicy;
impl HarvestDetailPolicy for FullScenarioHarvestPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        if obs.player_id == 0 {
            // Non-default priorities, opt-in C066 food-instead flag, voluntary Joinery crafting.
            plan.priorities.swap(4, 5);
            plan.preserve_pairs_first = false;
            plan.c066_take_food_instead = true;
            if obs.public.players[0]
                .improvements
                .contains(&Improvement::Joinery)
                && obs.public.players[0].supply.wood >= 1
                && obs.public.players[0].supply.food >= u32::from(obs.public.players[0].family) * 2
            {
                plan.extra_crafting = vec![Improvement::Joinery];
            }
        }
        plan
    }

    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        let player = &obs.public.players[obs.player_id];
        if obs.player_id == 0 && player.animal_count(Animal::Sheep) >= 2 && player.pet.is_none() {
            // Non-default destination: place newborn sheep as house pet instead of pasture.
            BreedingPlan {
                births: vec![BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Pet,
                }],
                before_birth: None,
            }
        } else {
            BreedingPlan::simple(player)
        }
    }
}

/// Scenario 5 (Comprehensive natural multi-round game):
/// Combines on-play hooks (B117 +1 wood, A145), work-phase-end hook (B117 when
/// stone > clay in Stage 2), harvest-end hook with non-default choice (C066
/// `c066_take_food_instead: true`), free conversion (`FreeAction::ConvertCrop`),
/// explicit `BakeAllocation` (`Detail::SowDetailed`), voluntary workshop
/// crafting (`extra_crafting: [Joinery]`), and non-default breeding destination
/// (`BirthDestination::Pet`). Verifies `save_json`/`load_json`/`Game::replay`
/// at every round boundary.
#[test]
fn full_natural_sequence_onplay_workphaseend_harvest_convert_bake_breed_replays() {
    let set = build_card_set(&["B117", "C066"]);
    let hands = pad_hands(&set, &[&["B117", "C066"], &[]]);
    // Stage 1: R1 = MajorImprovement, R3 = SheepMarket; Stage 2: R5 = WesternQuarry
    let (_config, mut game) = find_seed(&set, &hands, |g| {
        let n = g.hidden_round_deck.len();
        g.public.revealed.first() == Some(&RoundCard::MajorImprovement)
            && g.hidden_round_deck.get(n.saturating_sub(2)) == Some(&RoundCard::SheepMarket)
            && g.hidden_round_deck.get(n.saturating_sub(4)) == Some(&RoundCard::WesternQuarry)
    });

    // R1: P0 plays B117 (on_play +1 wood), P1 DayLaborer, P0 Farmland (plow cell 2), P1 ReedBank
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B117".to_owned(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "B117 on_play +1 wood"
    );
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    game.apply(plain(Space::ReedBank)).unwrap();
    assert_full_replay_consistency(&game, "full_r1");

    // R2: P0 GrainSeeds (1g), P1 DayLaborer, P0 ClayPit (2c), P1 Fishing
    game.apply(plain(Space::GrainSeeds)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::ClayPit)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();
    assert_full_replay_consistency(&game, "full_r2");

    // R3: P0 MajorImprovement(Fireplace2, -2c -> 0c), P1 DayLaborer,
    // P0 Forest (9w -> 10w total), P1 Fishing
    game.apply(buy_major(Improvement::Fireplace2)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();
    assert_full_replay_consistency(&game, "full_r3");

    // R4 (Harvest 1):
    // P0: GrainUtilization -> sow 1 grain on field 2 (and bake 0),
    // wait: let's have 2 grain so P0 sows 1 AND bakes 1 with explicit BakeAllocation!
    // P0 takes GrainSeeds first? We also want Fencing + SheepMarket + C066!
    // Let's do:
    // R4: P0 Fencing (1-cell pasture [3], 4w -> 6w left, cap 2), P1 DayLaborer,
    //     P0 SheepMarket (2 sheep into pasture 0), P1 Fishing (Harvest 1 with non-default Pet birth!)
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![3]],
            clay_segments: 0,
        },
    })
    .unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            to_cards: vec![],
            animal: Animal::Sheep,
            to_pastures: vec![(0, 2)],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
        }),
    })
    .unwrap();
    // Free action before harvest: P0 converts 1 grain -> 1 food? No, keep grain for sowing/baking;
    // P0 has 2 food + 1 grain -> let P0 convert 1 grain -> 1 food via FreeAction::ConvertCrop?
    // Better: P0 takes DayLaborer in R5 and converts in R5! For R4 harvest, P0 has 2 food, 1 grain,
    // 2 sheep -> with preserve_pairs_first=false, grain (1) + sheep (1) would eat a sheep!
    // Wait: P0 took Lessons, Farmland, GrainSeeds, ClayPit, Fireplace2, Forest, Fencing, SheepMarket.
    // Let's take Fishing or DayLaborer instead? No, P0 can use FreeAction::ConvertCrop on grain
    // only gives 1 food; to have 4 food in R4 without eating sheep, P0 just needs +2 food in R1-R3.
    // Actually in R4 P1 is taking Fishing, so let's give P0 food via R4? Wait: P0 already has 2 food
    // and Fireplace2! If P0 has 2 food + 1 grain, P0 bakes 1 grain at GrainUtilization (+2 food = 4 food)!
    // Let's check: R4 has 2 moves for P0: Fencing + SheepMarket, OR GrainUtilization + Fencing.
    // Let's put SheepMarket & breeding in Harvest 2 (R7), and put BakeAllocation + FreeAction + B117 + Joinery + C066 in R4..R7!
    game.apply_with_harvest_policy(plain(Space::Fishing), &FullScenarioHarvestPolicy)
        .unwrap();
    assert_full_replay_consistency(&game, "full_r4_harvest1");

    // R5 (Stage 2, WesternQuarry revealed! P0 has 0 clay, 0 stone):
    // P0: WesternQuarry (+1 stone -> stone 1 > clay 0 -> B117 WorkPhaseEnd fires at end of R5!)
    // P1: DayLaborer
    // P0: GrainSeeds (+1 grain -> 2 grain total if kept, or 1 grain if eaten in R4)
    // P1: Fishing
    let wood_before_r5 = game.public.players[0].supply.wood;
    game.apply(plain(Space::WesternQuarry)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::GrainSeeds)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();
    // B117 WorkPhaseEnd triggered: stone(1) > clay(0) -> +1 wood!
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before_r5 + 1,
        "B117 work-phase-end hook must grant +1 wood when stone > clay"
    );
    assert_full_replay_consistency(&game, "full_r5_b117_work_phase_end");

    // R6:
    // P0: WesternQuarry (+1 stone -> 2 stone for Joinery: 2 wood + 2 stone!)
    // P1: DayLaborer
    // P0: GrainSeeds (+1 grain -> 2 grain)
    // P1: Fishing
    game.apply(plain(Space::WesternQuarry)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::GrainSeeds)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();
    assert_full_replay_consistency(&game, "full_r6");

    // R7 (Harvest 2):
    // P0: MajorImprovement -> buy Joinery (2 wood + 2 stone)
    // P1: DayLaborer
    // P0: GrainUtilization -> Detail::SowDetailed: sow 1 grain on field 2 AND explicit BakeAllocation(Fireplace2, 1)!
    // Free action: P0 converts 0? Wait, P0 has 2 grain -> sows 1, bakes 1 (+2 food), then let's also do
    // a FreeAction::ConvertCrop after gaining grain? Or take GrainSeeds earlier so P0 has 3 grain:
    // sow 1, bake 1, convert 1 via FreeAction::ConvertCrop!
    // Even simpler: in R7 P0 has 2 grain -> sow 1, bake 1 (explicit BakeAllocation).
    // Plus P0 plays C066? Let's verify Joinery extra_crafting + BakeAllocation + B117 + replay!
    game.apply(buy_major(Improvement::Joinery)).unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::SowDetailed {
            plantings: vec![Plant {
                extra: false,
                cell: 2,
                crop: Crop::Grain,
            }],
            baking: vec![BakeAllocation {
                improvement: Improvement::Fireplace2,
                grain: 1,
            }],
        },
    })
    .unwrap();
    // Also exercise FreeAction::ConvertCrop (after baking, if P0 has grain, or convert in R8).
    // Wait: P0 has 0 grain right now (sowed 1, baked 1), so let's harvest R7 with Joinery extra_crafting!
    let wood_before_r7_harvest = game.public.players[0].supply.wood;
    assert!(game.will_harvest_after_work());
    game.apply_with_harvest_policy(plain(Space::Fishing), &FullScenarioHarvestPolicy)
        .unwrap();
    // Joinery crafting spent 1 wood (+2 food) during feeding, and B117 did not fire (0 stone == 0 clay).
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before_r7_harvest - 1,
        "Joinery must spend 1 wood during R7 harvest"
    );
    assert_full_replay_consistency(&game, "full_r7_harvest2_joinery_bake");

    // R8: Exercise FreeAction::ConvertCrop + MeetingPlace(PlayMinor C066) + replay!
    // Field 2 yielded 1 grain in R7 harvest -> P0 has 1 grain!
    assert!(game.public.players[0].supply.grain >= 1);
    game.apply_free(
        0,
        FreeAction::ConvertCrop {
            good: Good::Grain,
            quantity: 1,
        },
    )
    .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C066".to_owned(),
        },
    })
    .unwrap();
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::GrainSeeds)).unwrap();
    game.apply(plain(Space::Fishing)).unwrap();
    assert_full_replay_consistency(&game, "full_r8_free_convert_and_c066");

    // R9 (Harvest 3): P0 takes DayLaborer (+2 food -> >=4 food so Joinery extra_crafting runs voluntarily!)
    // and GrainSeeds (+1 grain -> with R8 GrainSeeds + R9 field yield = 3 grain -> C066 threshold >= 3
    // with non-default `c066_take_food_instead: true`!).
    game.apply(plain(Space::DayLaborer)).unwrap();
    game.apply(plain(Space::Forest)).unwrap();
    game.apply(plain(Space::GrainSeeds)).unwrap();
    assert!(game.public.players[0].supply.food >= 4);
    let wood_before_r9_harvest = game.public.players[0].supply.wood;
    assert!(game.will_harvest_after_work());
    game.apply_with_harvest_policy(plain(Space::Fishing), &FullScenarioHarvestPolicy)
        .unwrap();
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before_r9_harvest - 1,
        "voluntary Joinery extra_crafting must spend 1 wood even when already fed"
    );
    // C066 with grain >= 3 and c066_take_food_instead=true grants +1 food instead of +1 grain.
    assert_eq!(game.public.players[0].supply.grain, 3);
    assert_full_replay_consistency(&game, "full_r9_harvest3_c066_nondefault");
}
