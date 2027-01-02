//! Real Web Session & replay integration tests for E128 馬具屋 (Saddler).

use agricola_re_ai::breeding::BreedingPlan;
use agricola_re_ai::cards::{
    all_per_card_definitions, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{
    neighbors, Config, Game, Good, Improvement, RoundCard, Space, Tile,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::web::Session;
use serde_json::{json, Value};

const QUIET_SPACES: &[&str] = &[
    "clay_pit",
    "reed_bank",
    "fishing",
    "day_laborer",
    "traveling_players",
    "grain_seeds",
    "forest",
    "copse",
    "grove",
];

const NO_FOOD_QUIET_SPACES: &[&str] = &[
    "clay_pit",
    "reed_bank",
    "grain_seeds",
    "forest",
    "copse",
    "grove",
];

fn e128_definition() -> CardDefinition {
    all_per_card_definitions()
        .into_iter()
        .find(|card| card.id == "E128")
        .expect("E128 definition must be registered")
}

fn setup_occ(id: &str, gains: &[(Good, u32)]) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: gains
            .iter()
            .map(|&(good, amount)| CardEffect::OnPlayGain { good, amount })
            .collect(),
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn plain_card(id: &str, kind: CardKind) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn build_card_set(extra: Vec<CardDefinition>) -> CardSet {
    let mut definitions = vec![e128_definition()];
    definitions.extend(extra);
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count = definitions.iter().filter(|c| c.kind == kind).count();
        for i in count..14 {
            definitions.push(plain_card(&format!("E128_FILL_{}_{i}", kind as u8), kind));
        }
    }
    CardSet { definitions }
}

fn fill_hand(card_set: &CardSet, kind: CardKind, mut hand: Vec<String>) -> Vec<String> {
    for card in &card_set.definitions {
        if hand.len() >= 7 {
            break;
        }
        if card.kind == kind && !hand.contains(&card.id) && card.id.starts_with("E128_FILL_") {
            hand.push(card.id.clone());
        }
    }
    hand
}

fn build_hands(
    card_set: &CardSet,
    p0_occs: &[&str],
    p0_minors: &[&str],
    p1_occs: &[&str],
    p1_minors: &[&str],
) -> Vec<Vec<String>> {
    let mut p0 = fill_hand(
        card_set,
        CardKind::Occupation,
        p0_occs.iter().map(|s| (*s).to_owned()).collect(),
    );
    p0.extend(fill_hand(
        card_set,
        CardKind::MinorImprovement,
        p0_minors.iter().map(|s| (*s).to_owned()).collect(),
    ));
    let mut p1_occ_seed: Vec<String> = p1_occs.iter().map(|s| (*s).to_owned()).collect();
    for card in &card_set.definitions {
        if p1_occ_seed.len() >= 7 {
            break;
        }
        if card.kind == CardKind::Occupation
            && card.id.starts_with("E128_FILL_")
            && !p0.contains(&card.id)
            && !p1_occ_seed.contains(&card.id)
        {
            p1_occ_seed.push(card.id.clone());
        }
    }
    let mut p1_minor_seed: Vec<String> = p1_minors.iter().map(|s| (*s).to_owned()).collect();
    for card in &card_set.definitions {
        if p1_minor_seed.len() >= 7 {
            break;
        }
        if card.kind == CardKind::MinorImprovement
            && card.id.starts_with("E128_FILL_")
            && !p0.contains(&card.id)
            && !p1_minor_seed.contains(&card.id)
        {
            p1_minor_seed.push(card.id.clone());
        }
    }
    let mut p1 = p1_occ_seed;
    p1.extend(p1_minor_seed);
    vec![p0, p1]
}

fn game_with_major_in_round1(
    card_set: CardSet,
    hands: Vec<Vec<String>>,
    start_player: usize,
) -> (Config, Game) {
    for seed in 1..200u64 {
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        let game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            card_set.clone(),
            hands.clone(),
            start_player,
        )
        .expect("game builds");
        if game.public.revealed.contains(&RoundCard::MajorImprovement) {
            return (config, game);
        }
    }
    panic!("no seed revealed MajorImprovement in round 1");
}

fn wrap_save(game: &Game) -> Value {
    json!({
        "format": "agricola-web-save",
        "schema_version": 1,
        "session": { "mcts": false, "budget": 1 },
        "game": game.save_value().expect("save_value"),
    })
}

fn session_from_game(config: Config, game: &Game) -> Session {
    let mut session = Session::new(config).expect("session builds");
    session
        .import_save(&wrap_save(game))
        .expect("import_save succeeds");
    session.advance_cpu().expect("advance cpu to human turn");
    session
}

fn is_field_value(cell: &Value) -> bool {
    cell["tile"].as_str() == Some("Field")
        || cell["tile"]
            .as_object()
            .is_some_and(|obj| obj.contains_key("Field"))
}

fn field_count_value(player: &Value) -> usize {
    player["farm"]
        .as_array()
        .expect("farm array")
        .iter()
        .filter(|cell| is_field_value(cell))
        .count()
}

fn field_count_game(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

fn legal_includes(view: &Value, space: &str) -> bool {
    view["legal"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|item| item.as_str() == Some(space)))
}

fn market_includes(view: &Value, item: &str) -> bool {
    view["public"]["improvement_market"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|entry| entry.as_str() == Some(item)))
}

fn has_string(arr: &Value, needle: &str) -> bool {
    arr.as_array()
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(needle)))
}

fn finish_simple_harvest(session: &mut Session) {
    for _ in 0..8 {
        let view = session.view();
        let Some(phase) = view["harvest"]["phase"].as_str() else {
            return;
        };
        match phase {
            "feeding" => {
                session
                    .harvest(&json!({ "feeding": FeedingPlan::default() }))
                    .expect("feeding succeeds");
            }
            "breeding" => {
                session
                    .harvest(&json!({
                        "breeding": BreedingPlan {
                            births: vec![],
                            before_birth: None,
                            e090_plows: 0,
                        }
                    }))
                    .expect("breeding succeeds");
            }
            other => panic!("unexpected harvest phase: {other}"),
        }
    }
    panic!("harvest did not finish");
}

fn drive_until(
    session: &mut Session,
    spaces: &[&str],
    done: impl Fn(&Value) -> bool,
) -> Value {
    for _ in 0..200 {
        let view = session.view();
        if done(&view) {
            return view;
        }
        assert!(
            view["decision"].is_null(),
            "unexpected decision while driving: {}",
            view["decision"]
        );
        if !view["harvest"].is_null() {
            finish_simple_harvest(session);
            continue;
        }
        assert_eq!(view["public"]["finished"], false, "game finished too early");
        let space = spaces
            .iter()
            .copied()
            .find(|s| legal_includes(&view, s))
            .expect("a quiet space must be legal");
        session
            .play(&json!({ "space": space, "detail": "None" }))
            .expect("quiet play succeeds");
    }
    panic!("drive_until exceeded step budget");
}

fn ready_human(view: &Value, space: &str) -> bool {
    view["decision"].is_null()
        && view["harvest"].is_null()
        && view["public"]["active_player"] == 0
        && legal_includes(view, space)
}

fn assert_save_replay_matches(config: Config, session: &Session) {
    let save = session.export_save().expect("export_save succeeds");
    let replayed = Game::load_value(&save["game"]).expect("Game::load_value replay succeeds");
    let mut loaded = Session::new(config).expect("reload session builds");
    loaded.import_save(&save).expect("import_save succeeds");
    assert_eq!(loaded.view()["public"], session.view()["public"]);
    let save2 = loaded.export_save().expect("re-export succeeds");
    let replayed2 = Game::load_value(&save2["game"]).expect("second replay succeeds");
    assert_eq!(replayed.state_hash(), replayed2.state_hash());
}

#[test]
fn e128_web_accept_cancel_decline_upgrade_minor_and_replay() {
    let card_set = build_card_set(vec![
        setup_occ(
            "E128_SETUP",
            &[(Good::Clay, 10), (Good::Food, 6), (Good::Wood, 4)],
        ),
        plain_card("E128_MINOR", CardKind::MinorImprovement),
    ]);
    let hands = build_hands(&card_set, &["E128_SETUP", "E128"], &["E128_MINOR"], &[], &[]);
    let (config, game) = game_with_major_in_round1(card_set, hands, 0);
    let mut session = session_from_game(config.clone(), &game);

    // Play setup and E128 occupations.
    drive_until(&mut session, QUIET_SPACES, |v| ready_human(v, "lessons"));
    session
        .play(&json!({
            "space": "lessons",
            "detail": { "PlayOccupation": { "card_id": "E128_SETUP" } }
        }))
        .expect("play setup");
    drive_until(&mut session, QUIET_SPACES, |v| ready_human(v, "lessons"));
    session
        .play(&json!({
            "space": "lessons",
            "detail": { "PlayOccupation": { "card_id": "E128" } }
        }))
        .expect("play E128");
    assert!(has_string(
        &session.view()["public"]["players"][0]["played_cards"],
        "E128"
    ));

    // Minor improvement on Major Improvement space must NOT trigger E128.
    let view = drive_until(&mut session, QUIET_SPACES, |v| {
        ready_human(v, "major_improvement")
    });
    let food_before_minor = view["public"]["players"][0]["supply"]["food"]
        .as_u64()
        .expect("food");
    let fields_before_minor = field_count_value(&view["public"]["players"][0]);
    session
        .play(&json!({
            "space": "major_improvement",
            "detail": { "PlayMinor": { "card_id": "E128_MINOR" } }
        }))
        .expect("play minor on major_improvement");
    let after_minor = session.view();
    assert!(after_minor["decision"].is_null());
    assert!(has_string(
        &after_minor["public"]["players"][0]["played_cards"],
        "E128_MINOR"
    ));
    assert_eq!(
        after_minor["public"]["players"][0]["supply"]["food"].as_u64(),
        Some(food_before_minor)
    );
    assert_eq!(
        field_count_value(&after_minor["public"]["players"][0]),
        fields_before_minor
    );

    // Build a Fireplace -> optional 1-food plow offered without charging up front.
    let view = drive_until(&mut session, QUIET_SPACES, |v| {
        ready_human(v, "major_improvement")
            && (market_includes(v, "fireplace2") || market_includes(v, "fireplace3"))
    });
    let fp = if market_includes(&view, "fireplace2") {
        "fireplace2"
    } else {
        "fireplace3"
    };
    let food_before = view["public"]["players"][0]["supply"]["food"]
        .as_u64()
        .expect("food");
    let fields_before = field_count_value(&view["public"]["players"][0]);
    session
        .play(&json!({
            "space": "major_improvement",
            "detail": { "Buy": { "improvement": fp, "instant_bake": 0 } }
        }))
        .expect("buy fireplace opens E128 pending");
    let pending_view = session.view();
    let dec = &pending_view["decision"];
    assert_eq!(dec["type"], "farmland_plow");
    assert_eq!(dec["source_card"], "E128");
    assert_eq!(dec["amount"], 1);
    assert_eq!(dec["cost"], json!(["food", 1]));
    let dec_id = dec["decision_id"].as_u64().expect("decision_id");
    let sites: Vec<usize> = dec["valid_sites"]
        .as_array()
        .expect("valid_sites")
        .iter()
        .map(|c| c.as_u64().expect("cell") as usize)
        .collect();
    assert!(sites.len() >= 2);
    assert_eq!(
        pending_view["public"]["players"][0]["supply"]["food"].as_u64(),
        Some(food_before)
    );
    assert_eq!(
        field_count_value(&pending_view["public"]["players"][0]),
        fields_before
    );
    assert!(session.export_save().is_err());

    // Wrong id, out-of-range cell, duplicate, and multi-cell are rejected atomically.
    assert!(session
        .resolve_decision(&json!({ "decision_id": dec_id + 1, "cell": sites[0] }))
        .is_err());
    assert!(session
        .resolve_decision(&json!({ "decision_id": dec_id, "cell": 99 }))
        .is_err());
    assert!(session
        .resolve_decision(&json!({ "decision_id": dec_id, "cells": [sites[0], sites[0]] }))
        .is_err());
    assert!(session
        .resolve_decision(&json!({ "decision_id": dec_id, "cells": [sites[0], sites[1]] }))
        .is_err());
    assert_eq!(session.view()["decision"]["decision_id"], json!(dec_id));

    // Cancel rolls back completely.
    session
        .resolve_decision(&json!({ "decision_id": dec_id, "cancel": true }))
        .expect("cancel succeeds");
    let cancelled = session.view();
    assert!(cancelled["decision"].is_null());
    assert!(!has_string(&cancelled["public"]["players"][0]["improvements"], fp));
    assert_eq!(
        cancelled["public"]["players"][0]["supply"]["food"].as_u64(),
        Some(food_before)
    );
    assert_eq!(
        field_count_value(&cancelled["public"]["players"][0]),
        fields_before
    );
    assert!(ready_human(&cancelled, "major_improvement"));

    // Re-buy and accept a non-zero valid cell.
    session
        .play(&json!({
            "space": "major_improvement",
            "detail": { "Buy": { "improvement": fp, "instant_bake": 0 } }
        }))
        .expect("re-buy fireplace");
    let pending2 = session.view();
    let dec2 = &pending2["decision"];
    let dec2_id = dec2["decision_id"].as_u64().expect("decision_id");
    let sites2: Vec<usize> = dec2["valid_sites"]
        .as_array()
        .expect("valid_sites")
        .iter()
        .map(|c| c.as_u64().expect("cell") as usize)
        .collect();
    let site1 = sites2.iter().copied().find(|&c| c != 0).unwrap_or(sites2[0]);
    session
        .resolve_decision(&json!({ "decision_id": dec2_id, "cell": site1 }))
        .expect("accept plow");
    let accepted = session.view();
    assert!(accepted["decision"].is_null());
    assert_eq!(
        accepted["public"]["players"][0]["supply"]["food"].as_u64(),
        Some(food_before - 1)
    );
    assert_eq!(
        field_count_value(&accepted["public"]["players"][0]),
        fields_before + 1
    );
    assert!(is_field_value(&accepted["public"]["players"][0]["farm"][site1]));
    assert!(has_string(&accepted["public"]["players"][0]["improvements"], fp));
    assert_save_replay_matches(config.clone(), &session);

    // Upgrade returning Fireplace -> Cooking Hearth also triggers E128 with adjacency rules.
    let view = drive_until(&mut session, QUIET_SPACES, |v| {
        ready_human(v, "major_improvement")
            && (market_includes(v, "hearth4") || market_includes(v, "hearth5"))
    });
    let hearth = if market_includes(&view, "hearth4") {
        "hearth4"
    } else {
        "hearth5"
    };
    let food_before_upgrade = view["public"]["players"][0]["supply"]["food"]
        .as_u64()
        .expect("food");
    let fields_before_upgrade = field_count_value(&view["public"]["players"][0]);
    session
        .play(&json!({
            "space": "major_improvement",
            "detail": {
                "BuyWithMode": {
                    "improvement": hearth,
                    "instant_baking": [],
                    "mode": { "Exchange": fp }
                }
            }
        }))
        .expect("upgrade fireplace to hearth");
    let up_view = session.view();
    let dec3 = &up_view["decision"];
    assert_eq!(dec3["type"], "farmland_plow");
    assert_eq!(dec3["source_card"], "E128");
    assert_eq!(dec3["cost"], json!(["food", 1]));
    let dec3_id = dec3["decision_id"].as_u64().expect("decision_id");
    let adj = neighbors(site1);
    let sites3: Vec<usize> = dec3["valid_sites"]
        .as_array()
        .expect("valid_sites")
        .iter()
        .map(|c| c.as_u64().expect("cell") as usize)
        .collect();
    assert!(!sites3.is_empty());
    assert!(sites3.iter().all(|c| adj.contains(c)));

    // Reject a non-adjacent empty cell atomically.
    let non_adj = (0..15)
        .find(|&c| {
            c != site1
                && !sites3.contains(&c)
                && up_view["public"]["players"][0]["farm"][c]["tile"].as_str() == Some("Empty")
        })
        .expect("non-adjacent empty cell exists");
    assert!(session
        .resolve_decision(&json!({ "decision_id": dec3_id, "cell": non_adj }))
        .is_err());

    // Decline charges 0 food and plows 0 fields while keeping the upgrade.
    session
        .resolve_decision(&json!({ "decision_id": dec3_id, "cell": Value::Null }))
        .expect("decline plow");
    let declined = session.view();
    assert!(declined["decision"].is_null());
    assert_eq!(
        declined["public"]["players"][0]["supply"]["food"].as_u64(),
        Some(food_before_upgrade)
    );
    assert_eq!(
        field_count_value(&declined["public"]["players"][0]),
        fields_before_upgrade
    );
    assert!(has_string(
        &declined["public"]["players"][0]["improvements"],
        hearth
    ));
    assert!(!has_string(
        &declined["public"]["players"][0]["improvements"],
        fp
    ));
    assert_save_replay_matches(config, &session);
}

#[test]
fn e128_web_insufficient_food_does_not_offer_pending() {
    let card_set = build_card_set(vec![
        setup_occ("E128_CLAY", &[(Good::Clay, 4)]),
        setup_occ("E128_DRAIN", &[]),
    ]);
    let hands = build_hands(&card_set, &["E128", "E128_CLAY", "E128_DRAIN"], &[], &[], &[]);
    let (config, game) = game_with_major_in_round1(card_set, hands, 0);
    let mut session = session_from_game(config.clone(), &game);

    // Spend starting 2 food playing 2nd and 3rd occupations -> 0 food left.
    for occ in ["E128", "E128_CLAY", "E128_DRAIN"] {
        drive_until(&mut session, NO_FOOD_QUIET_SPACES, |v| {
            ready_human(v, "lessons")
        });
        session
            .play(&json!({
                "space": "lessons",
                "detail": { "PlayOccupation": { "card_id": occ } }
            }))
            .expect("play occupation");
    }
    let view = drive_until(&mut session, NO_FOOD_QUIET_SPACES, |v| {
        ready_human(v, "major_improvement")
            && (market_includes(v, "fireplace2") || market_includes(v, "fireplace3"))
    });
    assert_eq!(
        view["public"]["players"][0]["supply"]["food"].as_u64(),
        Some(0)
    );
    let fp = if market_includes(&view, "fireplace2") {
        "fireplace2"
    } else {
        "fireplace3"
    };
    session
        .play(&json!({
            "space": "major_improvement",
            "detail": { "Buy": { "improvement": fp, "instant_bake": 0 } }
        }))
        .expect("buy with 0 food");
    let after = session.view();
    assert!(after["decision"].is_null());
    assert!(has_string(&after["public"]["players"][0]["improvements"], fp));
    assert_eq!(after["public"]["players"][0]["supply"]["food"].as_u64(), Some(0));
    assert_eq!(field_count_value(&after["public"]["players"][0]), 0);
    assert_save_replay_matches(config, &session);
}

#[test]
fn e128_other_seat_isolation() {
    // Subcase A: seat 0 owns E128; seat 1 builds a major improvement -> no trigger.
    let card_set_a = build_card_set(vec![setup_occ(
        "E128_CPU_SETUP",
        &[(Good::Clay, 4), (Good::Food, 4)],
    )]);
    let hands_a = build_hands(&card_set_a, &["E128"], &[], &["E128_CPU_SETUP"], &[]);
    let (_, mut game_a) = game_with_major_in_round1(card_set_a, hands_a, 0);
    game_a
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E128".to_owned(),
            },
        })
        .expect("p0 plays E128");
    game_a
        .apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("p1 quiet");
    game_a
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("p0 quiet");
    game_a
        .apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("p1 quiet");
    assert_eq!(game_a.public.round, 2);
    game_a
        .apply_with_decisions(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("p0 quiet r2");
    game_a
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E128_CPU_SETUP".to_owned(),
            },
        })
        .expect("p1 plays setup r2");
    game_a
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("p0 quiet r2");
    let p0_food_before = game_a.public.players[0].supply.food;
    let fp_a = if game_a
        .public
        .improvement_market
        .contains(&Improvement::Fireplace2)
    {
        Improvement::Fireplace2
    } else {
        Improvement::Fireplace3
    };
    let tr = game_a
        .apply_with_decisions(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: fp_a,
                instant_bake: 0,
            },
        })
        .expect("p1 builds major");
    assert_eq!(tr, Transition::Completed);
    assert_eq!(game_a.public.players[0].supply.food, p0_food_before);
    assert_eq!(field_count_game(&game_a, 0), 0);
    assert_eq!(field_count_game(&game_a, 1), 0);
    assert!(game_a.public.players[1].improvements.contains(&fp_a));

    // Subcase B: seat 1 owns E128; seat 1 builds a major improvement -> pending belongs to seat 1.
    let card_set_b = build_card_set(vec![setup_occ(
        "E128_CPU_SETUP",
        &[(Good::Clay, 4), (Good::Food, 4)],
    )]);
    let hands_b = build_hands(&card_set_b, &[], &[], &["E128", "E128_CPU_SETUP"], &[]);
    let (_, mut game_b) = game_with_major_in_round1(card_set_b.clone(), hands_b.clone(), 1);
    game_b
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E128_CPU_SETUP".to_owned(),
            },
        })
        .expect("p1 setup");
    game_b
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("p0 quiet");
    game_b
        .apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("p1 quiet");
    game_b
        .apply_with_decisions(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("p0 quiet");
    assert_eq!(game_b.public.round, 2);
    game_b
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E128".to_owned(),
            },
        })
        .expect("p1 plays E128");
    game_b
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("p0 quiet r2");
    let p0_food_b = game_b.public.players[0].supply.food;
    let p1_food_b = game_b.public.players[1].supply.food;
    let fp_b = if game_b
        .public
        .improvement_market
        .contains(&Improvement::Fireplace2)
    {
        Improvement::Fireplace2
    } else {
        Improvement::Fireplace3
    };
    let tr_b = game_b
        .apply_with_decisions(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: fp_b,
                instant_bake: 0,
            },
        })
        .expect("p1 builds major with E128");
    let Transition::Paused(pending) = tr_b else {
        panic!("expected E128 pause for seat 1");
    };
    assert_eq!(pending.player, 1);
    assert!(matches!(
        &pending.kind,
        PendingKind::PlowFields {
            source_card,
            amount: 1,
            cost: Some((Good::Food, 1)),
            ..
        } if source_card == "E128"
    ));
    game_b
        .resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("seat 1 resolves E128");
    assert_eq!(game_b.public.players[0].supply.food, p0_food_b);
    assert_eq!(field_count_game(&game_b, 0), 0);
    assert_eq!(game_b.public.players[1].supply.food, p1_food_b - 1);
    assert_eq!(field_count_game(&game_b, 1), 1);

    // Web session never exposes seat 1's E128 offer to human seat 0.
    let (config_w, game_w) = game_with_major_in_round1(card_set_b, hands_b, 1);
    let mut session = session_from_game(config_w, &game_w);
    drive_until(&mut session, QUIET_SPACES, |v| {
        v["public"]["round"].as_u64() == Some(3) && v["public"]["active_player"] == 0
    });
    assert!(session.view()["decision"].is_null());
}

#[test]
fn e128_harvest_round_web_accept_and_replay() {
    let card_set = build_card_set(vec![setup_occ(
        "E128_SETUP",
        &[(Good::Clay, 10), (Good::Food, 12)],
    )]);
    let hands = build_hands(&card_set, &["E128_SETUP", "E128"], &[], &[], &[]);
    let (mut chosen, mut last_round_major_taken) = (None, true);
    for seed in 1..200u64 {
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        let game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            card_set.clone(),
            hands.clone(),
            1,
        )
        .expect("game builds");
        if !game.public.revealed.contains(&RoundCard::MajorImprovement) {
            continue;
        }
        let mut session = session_from_game(config.clone(), &game);
        drive_until(&mut session, QUIET_SPACES, |v| ready_human(v, "lessons"));
        session
            .play(&json!({
                "space": "lessons",
                "detail": { "PlayOccupation": { "card_id": "E128_SETUP" } }
            }))
            .expect("play setup");
        drive_until(&mut session, QUIET_SPACES, |v| ready_human(v, "lessons"));
        session
            .play(&json!({
                "space": "lessons",
                "detail": { "PlayOccupation": { "card_id": "E128" } }
            }))
            .expect("play E128");
        let view = drive_until(&mut session, QUIET_SPACES, |v| {
            v["public"]["round"].as_u64() == Some(4)
                && v["public"]["active_player"] == 0
                && v["public"]["workers_placed"][0].as_u64().unwrap_or(0) + 1
                    == v["public"]["work_quota"][0].as_u64().unwrap_or(0)
        });
        if ready_human(&view, "major_improvement")
            && (market_includes(&view, "fireplace2") || market_includes(&view, "fireplace3"))
        {
            chosen = Some((config, session, view));
            last_round_major_taken = false;
            break;
        }
    }
    assert!(!last_round_major_taken, "found a seed with major_improvement open on R4 final worker");
    let (config, mut session, view) = chosen.expect("harvest round session");
    let fp = if market_includes(&view, "fireplace2") {
        "fireplace2"
    } else {
        "fireplace3"
    };
    let food_before = view["public"]["players"][0]["supply"]["food"]
        .as_u64()
        .expect("food");
    session
        .play(&json!({
            "space": "major_improvement",
            "detail": { "Buy": { "improvement": fp, "instant_bake": 0 } }
        }))
        .expect("buy fireplace in harvest round");
    let pending = session.view();
    let dec = &pending["decision"];
    assert_eq!(dec["type"], "farmland_plow");
    assert_eq!(dec["source_card"], "E128");
    let dec_id = dec["decision_id"].as_u64().expect("decision_id");
    let site = dec["valid_sites"][0].as_u64().expect("site") as usize;
    assert_eq!(
        pending["public"]["players"][0]["supply"]["food"].as_u64(),
        Some(food_before)
    );
    session
        .resolve_decision(&json!({ "decision_id": dec_id, "cell": site }))
        .expect("accept E128 in harvest round");
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    finish_simple_harvest(&mut session);
    let after = session.view();
    assert_eq!(after["public"]["round"].as_u64(), Some(5));
    assert!(has_string(&after["public"]["players"][0]["improvements"], fp));
    assert_eq!(field_count_value(&after["public"]["players"][0]), 1);
    assert!(is_field_value(&after["public"]["players"][0]["farm"][site]));
    assert_eq!(
        after["public"]["players"][0]["supply"]["food"].as_u64(),
        Some(food_before - 1 - 4)
    );
    assert_save_replay_matches(config, &session);
}
