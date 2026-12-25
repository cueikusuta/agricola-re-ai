//! Integration and unit tests for D089 (厩番 / Stablehand, Issue #1310):
//! "Each time you build 1 or more fences, you may also build 1 stable without paying wood."

use agricola_re_ai::cards::{
    verified_band_d_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Good, RoundCard, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::{Config, Game};

fn new_game_with_d089(round: u8) -> Game {
    game_with_rewards(round, &[])
}

fn game_with_rewards(round: u8, rewards: &[&str]) -> Game {
    let mut definitions: Vec<CardDefinition> =
        verified_basic_card_set(2).expect("base 2p set").definitions;
    let d089 = verified_band_d_cards()
        .into_iter()
        .find(|d| d.id == "D089")
        .expect("D089 must exist in verified_band_d_cards");
    definitions.push(d089);
    for id in rewards {
        let card = agricola_re_ai::cards::all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == *id)
            .unwrap();
        definitions.insert(0, card);
    }

    let mut hand0: Vec<String> = vec!["D089".to_string()];
    let mut hand1: Vec<String> = Vec::new();
    let mut occ0 = 1usize;
    let mut min0 = 0usize;
    let mut occ1 = 0usize;
    let mut min1 = 0usize;
    for def in &definitions {
        if def.id == "D089" {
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
    let mut g = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 42,
            ..Config::default()
        },
        set,
        vec![hand0, hand1],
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

fn play_d089(g: &mut Game) {
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D089".to_string(),
        },
    })
    .expect("play D089 occupation");
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
}

fn ensure_round_card_revealed(g: &mut Game, card: RoundCard) {
    if !g.public.revealed.contains(&card) {
        g.public.revealed.push(card);
    }
}

fn stable_count(g: &Game, player: usize) -> usize {
    g.public.players[player]
        .farm
        .iter()
        .filter(|cell| cell.stable)
        .count()
}

#[test]
fn d089_registered_in_band_d_and_default_registry_not_in_2p_basic_preset() {
    let band_d = verified_band_d_cards();
    let d089 = band_d
        .iter()
        .find(|c| c.id == "D089")
        .expect("D089 in verified_band_d_cards");
    assert_eq!(d089.kind, CardKind::Occupation);
    assert!(d089.cost.is_empty());
    assert_eq!(d089.points, 0);
    assert_eq!(d089.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        d089.effects,
        vec![CardEffect::AfterFenceBuildStable {
            amount: 1,
            wood_cost: 0,
        }]
    );

    let registry = build_default_registry().expect("default registry");
    assert!(
        registry.iter().any(|c| c.external_id == "D089"),
        "D089 must be registered in build_default_registry"
    );

    let preset_2p = verified_basic_card_set(2).expect("2p basic preset");
    assert!(
        !preset_2p.definitions.iter().any(|c| c.id == "D089"),
        "D089 must not alter verified_basic_card_set(2)"
    );
}

#[test]
fn d089_fencing_offers_optional_free_stable_and_accept_builds_in_new_pasture_at_zero_wood() {
    let rewards = ["A043", "A074"];
    let mut g = game_with_rewards(2, &rewards);
    // The post-work scan passes both rewards before D089 offers the stable.
    for id in rewards {
        let pos = g.cards.hands[0].iter().position(|c| c == id).unwrap();
        let card = g.cards.hands[0].remove(pos);
        g.public.players[0].played_cards.push(card);
    }
    play_d089(&mut g);
    ensure_round_card_revealed(&mut g, RoundCard::Fencing);

    // Exact wood for a 1-cell pasture (4 fences) so 0 wood remains for the stable.
    g.public.players[0].supply.wood = 4;

    let tr = g
        .apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![2]],
            },
        })
        .expect("fencing action");
    assert!(
        matches!(tr, Transition::Paused(_)),
        "D089 must pause to offer an optional free stable after fencing"
    );

    let pasture_pos = match &g.pending().expect("pending decision").kind {
        PendingKind::BuildStable {
            source_card,
            valid_sites,
            wood_cost,
            trigger_space,
        } => {
            assert_eq!(source_card, "D089");
            assert_eq!(*wood_cost, 0);
            assert_eq!(*trigger_space, Space::Fencing);
            valid_sites
                .iter()
                .position(|&site| site == 2)
                .expect("newly fenced pasture cell 2 must be a valid stable site")
        }
        other => panic!("expected PendingKind::BuildStable, got {other:?}"),
    };

    // Save/load roundtrip while paused must preserve state_hash.
    let saved = serde_json::to_string(&g).expect("serialize paused D089 game");
    let mut g_loaded: Game = serde_json::from_str(&saved).expect("deserialize paused D089 game");
    assert_eq!(g.state_hash(), g_loaded.state_hash());

    let done = g
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(pasture_pos),
        })
        .expect("resolve D089 stable build");
    let done_loaded = g_loaded
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(pasture_pos),
        })
        .expect("resolve loaded D089 stable build");

    assert_eq!(done, Transition::Completed);
    assert_eq!(done_loaded, Transition::Completed);
    assert!(g.pending().is_none());
    assert!(g.public.players[0].farm[2].stable);
    assert_eq!(stable_count(&g, 0), 1);
    assert_eq!(g.public.players[0].supply.wood, 0);
    let deliveries = &g.public.players[0].round_space_deliveries;
    assert_eq!(deliveries.len(), 3);
    for round in 3..=5 {
        let entries = &deliveries[&round];
        assert_eq!(entries.len(), 2);
        for (id, good) in [("A043", Good::Food), ("A074", Good::Wood)] {
            let entry = entries.iter().find(|e| e.card_id == id).unwrap();
            assert_eq!(entry.payload, RoundSpacePayload::Good { good, amount: 1 });
        }
    }
    assert_eq!(g.state_hash(), g_loaded.state_hash());
}

#[test]
fn d089_decline_leaves_stables_and_wood_untouched() {
    let mut g = new_game_with_d089(2);
    play_d089(&mut g);
    ensure_round_card_revealed(&mut g, RoundCard::Fencing);

    g.public.players[0].supply.wood = 6;

    let tr = g
        .apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![2]],
            },
        })
        .expect("fencing action");
    assert!(matches!(tr, Transition::Paused(_)));

    let done = g
        .resolve_pending_and_resume(PendingResolution::BuildStable { site_index: None })
        .expect("decline D089 stable");
    assert_eq!(done, Transition::Completed);
    assert!(g.pending().is_none());
    assert_eq!(stable_count(&g, 0), 0);
    assert_eq!(g.public.players[0].supply.wood, 2);
}

#[test]
fn d089_multiple_fences_in_one_action_grants_at_most_one_stable() {
    let mut g = new_game_with_d089(2);
    play_d089(&mut g);
    ensure_round_card_revealed(&mut g, RoundCard::Fencing);

    // 2-cell pasture builds 6 fences in a single action; D089 grants only 1 stable.
    g.public.players[0].supply.wood = 6;

    let tr = g
        .apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![2, 3]],
            },
        })
        .expect("fencing 6 fences");
    assert!(matches!(tr, Transition::Paused(_)));
    assert_eq!(g.public.players[0].fences.len(), 6);

    let done = g
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(0),
        })
        .expect("resolve single free stable");
    assert_eq!(
        done,
        Transition::Completed,
        "building 6 fences in one action must offer only 1 stable, not 6"
    );
    assert!(g.pending().is_none());
    assert_eq!(stable_count(&g, 0), 1);
    assert_eq!(g.public.players[0].supply.wood, 0);
}

#[test]
fn d089_triggers_on_each_separate_fencing_action() {
    let mut g = new_game_with_d089(2);
    play_d089(&mut g);
    ensure_round_card_revealed(&mut g, RoundCard::Fencing);

    // First fencing action: 4 fences around cell 2 -> 1st free stable.
    g.public.players[0].supply.wood = 4;
    let tr1 = g
        .apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![2]],
            },
        })
        .expect("first fencing action");
    assert!(matches!(tr1, Transition::Paused(_)));
    let done1 = g
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(0),
        })
        .expect("accept first free stable");
    assert_eq!(done1, Transition::Completed);
    assert_eq!(stable_count(&g, 0), 1);

    // Second fencing action: 3 fences around adjacent cell 3 -> 2nd free stable.
    g.public.used.remove(&Space::Fencing);
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
    g.public.players[0].supply.wood = 3;

    let tr2 = g
        .apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![3]],
            },
        })
        .expect("second fencing action");
    assert!(
        matches!(tr2, Transition::Paused(_)),
        "D089 must trigger again on a subsequent fencing action"
    );
    let done2 = g
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(0),
        })
        .expect("accept second free stable");
    assert_eq!(done2, Transition::Completed);
    assert_eq!(stable_count(&g, 0), 2);
    assert_eq!(g.public.players[0].supply.wood, 0);
}

#[test]
fn d089_farm_redevelopment_triggers_only_when_fences_are_built() {
    // Case A: FarmRedevelopment with renovation only (0 fences) must NOT trigger D089.
    let mut g_no_fence = new_game_with_d089(2);
    play_d089(&mut g_no_fence);
    ensure_round_card_revealed(&mut g_no_fence, RoundCard::FarmRedevelopment);
    g_no_fence.public.players[0].supply.clay = 2;
    g_no_fence.public.players[0].supply.reed = 1;

    let tr_no_fence = g_no_fence
        .apply_with_decisions(Action {
            space: Space::FarmRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect("renovate without fencing");
    assert_eq!(
        tr_no_fence,
        Transition::Completed,
        "D089 must not trigger when FarmRedevelopment builds 0 fences"
    );
    assert_eq!(stable_count(&g_no_fence, 0), 0);

    // Case B: FarmRedevelopment with renovation + fences MUST trigger D089.
    let mut g_with_fence = new_game_with_d089(2);
    play_d089(&mut g_with_fence);
    ensure_round_card_revealed(&mut g_with_fence, RoundCard::FarmRedevelopment);
    g_with_fence.public.players[0].supply.clay = 2;
    g_with_fence.public.players[0].supply.reed = 1;
    g_with_fence.public.players[0].supply.wood = 4;

    let tr_with_fence = g_with_fence
        .apply_with_decisions(Action {
            space: Space::FarmRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![vec![2]],
            },
        })
        .expect("renovate and fence");
    assert!(
        matches!(tr_with_fence, Transition::Paused(_)),
        "D089 must trigger when FarmRedevelopment builds fences"
    );
    match &g_with_fence.pending().expect("pending").kind {
        PendingKind::BuildStable {
            source_card,
            wood_cost,
            trigger_space,
            ..
        } => {
            assert_eq!(source_card, "D089");
            assert_eq!(*wood_cost, 0);
            assert_eq!(*trigger_space, Space::FarmRedevelopment);
        }
        other => panic!("expected PendingKind::BuildStable, got {other:?}"),
    }
    let done = g_with_fence
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(0),
        })
        .expect("resolve FarmRedevelopment D089 stable");
    assert_eq!(done, Transition::Completed);
    assert_eq!(stable_count(&g_with_fence, 0), 1);
    assert_eq!(g_with_fence.public.players[0].supply.wood, 0);
}

#[test]
fn d089_respects_four_stable_cap_and_ignores_non_fencing_actions() {
    // 1. Non-fencing action does not trigger D089.
    let mut g_forest = new_game_with_d089(2);
    play_d089(&mut g_forest);
    let tr_forest = g_forest
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("forest action");
    assert_eq!(tr_forest, Transition::Completed);
    assert_eq!(stable_count(&g_forest, 0), 0);

    // 2. When player already has 4 stables, D089 cannot exceed the 4-stable limit.
    let mut g_cap = new_game_with_d089(2);
    play_d089(&mut g_cap);
    ensure_round_card_revealed(&mut g_cap, RoundCard::Fencing);
    for cell in [1usize, 6, 11, 12] {
        g_cap.public.players[0].farm[cell].stable = true;
    }
    g_cap.public.players[0].supply.wood = 4;

    let tr_cap = g_cap
        .apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![2]],
            },
        })
        .expect("fencing at 4-stable cap");
    assert_eq!(
        tr_cap,
        Transition::Completed,
        "D089 must not pause when player already has 4 stables"
    );
    assert_eq!(stable_count(&g_cap, 0), 4);
}
