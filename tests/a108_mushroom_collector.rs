//! A108 キノコ探し (Mushroom Collector): after the owner uses a wood
//! accumulation space (Forest/Copse/Grove on the current board), they MAY
//! exchange 1 wood for 2 food; the exchanged wood is placed back onto that
//! action space (`return_to: accumulation_space`).
//!
//! The spec contract cases (data/bga-card-tests/A108.json) pin the exchange
//! deltas (wood -1 / food +2 / space wood +1) and the non-wood silence. The
//! engine cases run the production dispatcher path (`Game::apply` and
//! `apply_with_decisions`), pin the headless decline (B017 precedent: the
//! one-shot default never spends), the non-owner silence, and every wood
//! space variant (Forest / Copse / Grove). The end-to-end case plays A108
//! through the Lessons action so the logged-action replay and save/load
//! reproduce the granted exchange.

use agricola_re_ai::cards::{card_set_for_game, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn config(players: usize, seed: u64, additional: bool) -> Config {
    Config {
        seed,
        additional_action_space_enabled: additional,
        players,
    }
}

/// A game whose active player owns A108 with `wood` wood in supply.
fn game_with_a108(cfg: Config, wood: u32) -> Game {
    let players = cfg.players;
    let mut game =
        Game::with_cards(cfg, card_set_for_game(players, true)).expect("valid card-enabled game");
    let seat = game.public.active_player;
    // Teleport A108 into exactly one zone (the B058/PR-#385 pattern): clear
    // every hand AND the undealt pile, otherwise a seed that did not deal
    // A108 leaves it in `undealt` while it also sits in the played area, and
    // the one-zone card partition breaks at the next full validation.
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A108");
    }
    game.cards.undealt.retain(|id| id != "A108");
    let owner = &mut game.public.players[seat];
    owner.played_cards.push("A108".to_string());
    owner.supply.wood = wood;
    game
}

/// Assert the paused decision is A108's optional exchange and confirm it.
fn confirm_pending_a108_exchange(game: &mut Game) {
    let pending = game
        .pending()
        .expect("A108 must pause on the exchange offer");
    let PendingKind::Custom {
        source_card,
        payload,
        ..
    } = &pending.kind
    else {
        panic!(
            "A108 offers a Custom optional decision, got {:?}",
            pending.kind
        );
    };
    assert_eq!(source_card, "A108");
    assert_eq!(
        payload.get("action").and_then(|v| v.as_str()),
        Some("optional_exchange"),
        "A108 rides the shared optional-exchange decision shape"
    );
    assert_eq!(
        payload
            .get("cost_good")
            .and_then(|v| serde_json::from_value::<agricola_re_ai::model::Good>(v.clone()).ok()),
        Some(agricola_re_ai::model::Good::Wood),
        "the printed exchange pays 1 wood"
    );
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": true }),
    })
    .expect("the confirmed A108 exchange must resume the action");
}

/// A108-normal (spec case, wood 1, Copse, exchange): supply wood -1, food +2,
/// and the exchanged wood lands on Copse (`space_wood_delta` +1).
#[test]
fn a108_normal_copse_exchange_returns_wood_to_space() {
    let mut game = game_with_a108(config(2, 0xA108, true), 1);
    let seat = game.public.active_player;
    let wood_before = game.public.players[seat].supply.wood;
    let food_before = game.public.players[seat].supply.food;

    let tr = game
        .apply_with_decisions(Action {
            space: Space::Copse,
            detail: Detail::None,
        })
        .expect("using Copse must be legal");
    // The pause happens AFTER the core action paid out Copse's own wood.
    let Transition::Paused(_) = tr else {
        panic!("A108 must offer the exchange after a wood accumulation space use");
    };
    let wood_after_space = game.public.players[seat].supply.wood;
    assert_eq!(
        wood_after_space,
        wood_before + 1,
        "Copse pays out its own 1 wood before the exchange offer"
    );
    assert!(
        !game.public.accumulations.contains_key(&Space::Copse),
        "Copse pays out everything it holds"
    );

    confirm_pending_a108_exchange(&mut game);

    let p = &game.public.players[seat];
    assert_eq!(
        p.supply.wood, wood_before,
        "spec A108-normal wood_delta -1: the exchange pays 1 of the 2 wood held"
    );
    assert_eq!(
        p.supply.food,
        food_before + 2,
        "spec A108-normal food_delta +2"
    );
    assert_eq!(
        game.public.accumulations.get(&Space::Copse),
        Some(&1),
        "spec A108-normal space_wood_delta +1: the exchanged wood is placed on Copse"
    );
}

/// The always-available Forest (2-player additional OFF) fires the same
/// exchange: round-1 Forest holds 3 wood, the confirmed exchange returns 1.
///
/// No save/load assertion here: A108 was teleported into play, and a state
/// reached outside the action log cannot be reproduced by the logged-action
/// replay (the B058 precedent). The Lessons end-to-end case below covers
/// save/load + replay integrity on the fully-logged path.
#[test]
fn a108_forest_round1_exchange_returns_wood_to_space() {
    let mut game = game_with_a108(config(2, 0xC0FFEE, false), 0);
    let seat = game.public.active_player;
    let wood_before = game.public.players[seat].supply.wood;
    let food_before = game.public.players[seat].supply.food;

    let tr = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("using Forest must be legal");
    assert!(matches!(tr, Transition::Paused(_)));
    let wood_after_space = game.public.players[seat].supply.wood;
    assert_eq!(wood_after_space, wood_before + 3, "Forest pays out 3 wood");

    confirm_pending_a108_exchange(&mut game);

    let p = &game.public.players[seat];
    assert_eq!(p.supply.wood, wood_before + 2, "3 gained - 1 exchanged");
    assert_eq!(p.supply.food, food_before + 2);
    assert_eq!(
        game.public.accumulations.get(&Space::Forest),
        Some(&1),
        "the exchanged wood is placed back onto Forest"
    );
}

/// The 3-player Grove (2 wood) fires the exchange too: one effect per space
/// covers Forest / Copse / Grove.
#[test]
fn a108_three_players_grove_exchange_returns_wood_to_space() {
    let mut game = game_with_a108(config(3, 0x5157, false), 0);
    let seat = game.public.active_player;
    let food_before = game.public.players[seat].supply.food;

    let tr = game
        .apply_with_decisions(Action {
            space: Space::Grove,
            detail: Detail::None,
        })
        .expect("using Grove must be legal");
    assert!(matches!(tr, Transition::Paused(_)));

    confirm_pending_a108_exchange(&mut game);

    let p = &game.public.players[seat];
    assert_eq!(p.supply.wood, 1, "Grove 2 wood - 1 exchanged");
    assert_eq!(p.supply.food, food_before + 2);
    assert_eq!(
        game.public.accumulations.get(&Space::Grove),
        Some(&1),
        "the exchanged wood is placed back onto Grove"
    );
}

/// The headless one-shot `apply` declines the printed "may" exchange
/// (`PendingKind::default_resolution`, B017 precedent): the board state is
/// exactly the non-owner's — the exchange never spends or returns anything.
#[test]
fn a108_headless_apply_declines_and_matches_a_non_owner_game() {
    let mut owner_game = game_with_a108(config(2, 0xA108, false), 0);
    let owner_seat = owner_game.public.active_player;
    owner_game
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("headless Forest use must resolve with the declined default");
    assert!(!owner_game.has_pending());

    let mut plain_game = Game::with_cards(config(2, 0xA108, false), card_set_for_game(2, true))
        .expect("valid card-enabled game");
    let plain_seat = plain_game.public.active_player;
    assert_eq!(plain_seat, owner_seat, "same seed, same seat");
    plain_game
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("plain Forest use resolves");

    let owner_p = &owner_game.public.players[owner_seat];
    let plain_p = &plain_game.public.players[plain_seat];
    assert_eq!(
        owner_p.supply.wood, plain_p.supply.wood,
        "declined A108 = no exchange"
    );
    assert_eq!(
        owner_p.supply.food, plain_p.supply.food,
        "declined A108 grants no food"
    );
    assert_eq!(
        owner_game.public.accumulations.get(&Space::Forest),
        plain_game.public.accumulations.get(&Space::Forest),
        "declined A108 returns no wood to Forest"
    );
    assert_eq!(
        owner_game.public.accumulations.get(&Space::Forest),
        None,
        "nothing was returned: Forest paid out everything"
    );
}

/// A108-not-triggered (spec case, wood 1, Fishing): a non-wood space never
/// offers the exchange — the action completes without a pause.
#[test]
fn a108_not_triggered_on_fishing() {
    let mut game = game_with_a108(config(2, 0xA108, false), 1);
    let seat = game.public.active_player;
    let wood_before = game.public.players[seat].supply.wood;

    let tr = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("using Fishing must be legal");
    assert_eq!(
        tr,
        Transition::Completed,
        "A108 must not pause on a non-wood space"
    );
    assert_eq!(
        game.public.players[seat].supply.wood, wood_before,
        "no wood was spent: the exchange never fired"
    );
    assert!(!game.has_pending());
}

/// Only the card owner is offered the exchange: another seat using a wood
/// space completes without a pause and the owner's supply is untouched.
#[test]
fn a108_non_owner_use_is_ignored() {
    let mut game = Game::with_cards(config(2, 0xA108, false), card_set_for_game(2, true))
        .expect("valid card-enabled game");
    let actor = game.public.active_player;
    let owner = 1 - actor;
    // Teleport A108 into the owner's played area so it still occupies
    // exactly one zone (see `game_with_a108`).
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A108");
    }
    game.cards.undealt.retain(|id| id != "A108");
    game.public.players[owner]
        .played_cards
        .push("A108".to_string());
    game.public.players[owner].supply.wood = 3;
    let owner_food = game.public.players[owner].supply.food;
    let owner_wood = game.public.players[owner].supply.wood;

    let tr = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("the non-owner's Forest use must resolve");
    assert_eq!(
        tr,
        Transition::Completed,
        "A108 must not pause for a non-owner's wood space use"
    );
    assert_eq!(game.public.players[owner].supply.wood, owner_wood);
    assert_eq!(game.public.players[owner].supply.food, owner_food);
}

/// End to end on the production dispatcher path: A108 is PLAYED through the
/// Lessons action (a logged action), the owner then uses Forest, confirms the
/// exchange, and the logged-action replay reproduces the exact post-exchange
/// state without a double grant.
#[test]
fn a108_played_via_lessons_then_forest_exchange_replays_exactly() {
    let set = card_set_for_game(2, true);
    assert!(
        set.definition("A108").is_some(),
        "A108 must be part of the implemented card pool"
    );
    let mut hands: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "A108")
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(
        occupations.len() >= 14,
        "the pool must fill two 7-occupation hands"
    );
    assert!(minors.len() >= 14, "the pool must fill two 7-minor hands");
    hands[0].push("A108".to_string());
    hands[0].extend_from_slice(&occupations[0..6]);
    hands[0].extend_from_slice(&minors[0..7]);
    hands[1].extend_from_slice(&occupations[6..13]);
    hands[1].extend_from_slice(&minors[7..14]);

    let mut game = Game::with_cards_and_hands_with_start_player(
        config(2, 0xA108, false),
        set.clone(),
        hands,
        0,
    )
    .expect("valid explicit A108 game");

    // Round 1, worker 1: play A108 through Lessons (logged action).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A108".to_string(),
        },
    })
    .expect("playing A108 through Lessons must be legal");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A108"));

    // Round 1 continues round-robin: seat 1 must place before seat 0's second
    // worker. Otherwise the Forest action below executes as the ACTIVE player
    // (seat 1), A108's owner-only offer never fires, and the pause assertion
    // fails (the A095 `opponent_places` precedent). Grain Seeds pays no food,
    // so seat 0's supplies and the Forest pile stay exact.
    assert_eq!(game.public.active_player, 1);
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("Grain Seeds must be legal for seat 1");
    assert_eq!(game.public.active_player, 0);

    // Round 1, worker 2: use Forest; the exchange offer pauses the chain.
    let wood_before = game.public.players[0].supply.wood;
    let food_before = game.public.players[0].supply.food;
    let tr = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest use must be legal");
    assert!(matches!(tr, Transition::Paused(_)));
    confirm_pending_a108_exchange(&mut game);

    let p = &game.public.players[0];
    assert_eq!(
        p.supply.wood,
        wood_before + 2,
        "Forest 3 wood - 1 exchanged"
    );
    assert_eq!(p.supply.food, food_before + 2);
    assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&1));

    // Save/load and logged-action replay land on the identical state, and the
    // replay does not double-apply the exchange.
    let hash = game.state_hash();
    let loaded = Game::load_json(&game.save_json().expect("save")).expect("load");
    assert_eq!(loaded.state_hash(), hash);
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("logged actions replay");
    assert_eq!(replayed.state_hash(), hash);
    assert_eq!(
        replayed.public.players[0].supply.wood,
        wood_before + 2,
        "the replay must not double-apply the exchange"
    );
    assert_eq!(replayed.public.accumulations.get(&Space::Forest), Some(&1));
}

/// The A108 definition shape: an occupation with no cost and exactly one
/// optional exchange effect per wood accumulation space.
#[test]
fn a108_definition_is_a_free_occupation_with_one_effect_per_wood_space() {
    let set: CardSet = CardSet {
        definitions: agricola_re_ai::cards::verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == "A108")
            .collect(),
    };
    let card = set.definition("A108").expect("A108 joins the band A pool");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "A108 has no cost");
    assert_eq!(card.points, 0);
    let mut spaces = Vec::new();
    for effect in &card.effects {
        let agricola_re_ai::cards::CardEffect::AfterWorkerOptionalExchange {
            space,
            give,
            give_amount,
            receive,
            receive_amount,
        } = effect
        else {
            panic!("A108 carries only optional exchange effects, got {effect:?}");
        };
        assert_eq!(*give, agricola_re_ai::model::Good::Wood);
        assert_eq!(*give_amount, 1);
        assert_eq!(*receive, agricola_re_ai::model::Good::Food);
        assert_eq!(*receive_amount, 2);
        spaces.push(*space);
    }
    spaces.sort();
    assert_eq!(
        spaces,
        vec![Space::Forest, Space::Copse, Space::Grove],
        "one exchange effect per wood accumulation space"
    );
}

/// The owner cannot pay (0 wood in supply): the after-worker dispatcher
/// resolves the effect without pausing (the handler's affordability gate).
#[test]
fn a108_unaffordable_exchange_resolves_without_a_pause() {
    use agricola_re_ai::card_events::dispatch_after_worker;
    use agricola_re_ai::cards::CardState;
    use agricola_re_ai::model::Player;
    use std::collections::{BTreeMap, BTreeSet};

    let set = CardSet {
        definitions: agricola_re_ai::cards::verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == "A108")
            .collect(),
    };
    let mut player = Player::new(0, 0);
    player.played_cards.push("A108".into());
    player.supply.wood = 0;
    let mut players = vec![player];
    let mut cards = CardState::default();
    let mut well = BTreeMap::new();
    let mut event_budget = 100u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let mut accumulations = BTreeMap::new();

    dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut vec![],
        &mut well,
        1,
        0,
        &BTreeSet::new(),
        &mut accumulations,
        &BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        true,
        &mut BTreeMap::new(),
    )
    .expect("the after-worker dispatch must succeed");
    assert!(
        pending.is_none(),
        "a 0-wood owner gets no exchange offer (a decline and an unpayable cost are indistinguishable)"
    );
}

fn web_a108_game() -> Game {
    web_game_with_mushroom(None)
}

/// The web fixtures' deal, pinned by card id (issues #2426 / #2730).
///
/// The pool orders cards by `CardId` (the canonical A001–E168 position), so a
/// hand sliced out of it (`minors[..7]`) re-deals every card after an
/// insertion point. Adding A003 ペーパーナイフ to the pool shifted the minor
/// improvements by one card, which changed the CPU's round-1 play and broke
/// `web_a108_owner_choices_are_not_defaulted_and_replay` even though A108
/// itself was untouched. These lists hold the deal the web cases were written
/// against, so the fixtures no longer read the pool's contents or order. A
/// pinned card that leaves the pool fails loudly in `CardState::from_hands`
/// (unknown card, or a hand of the wrong size) instead of silently re-dealing
/// both hands.
///
/// The lists snapshot the 2-player pool's own deal order, so they must be
/// copied from the pool, not from the implemented-card lists: A090 鋤職人 is
/// implemented, but its round-start effect is unwired, so
/// `has_unwired_gameplay_effect` keeps it out of every deal pool (pinned by
/// `tests/unified_deal_pool.rs`) and listing it here made `CardState::from_hands`
/// reject seat 0's hand with "unknown card A090".
const FIXTURE_OCCUPATIONS: [&str; 13] = [
    "A085", "A086", "A087", "A088", "A091", "A093", "A095", "A096", "A098", "A099", "A101", "A103",
    "A104",
];
const FIXTURE_MINORS: [&str; 14] = [
    "A001", "A002", "A004", "A005", "A006", "A007", "A008", "A009", "A011", "A012", "A013", "A014",
    "A015", "A016",
];

fn web_game_with_mushroom(companion: Option<&str>) -> Game {
    let set = card_set_for_game(2, true);
    let occupations: Vec<&str> = FIXTURE_OCCUPATIONS
        .iter()
        .copied()
        .filter(|id| *id != "A108" && Some(*id) != companion)
        .collect();
    let mut hands = [vec!["A108".to_owned()], Vec::new()];
    if let Some(id) = companion {
        hands[0].push(id.to_owned());
    }
    let remaining = 7 - hands[0].len();
    assert!(
        occupations.len() >= remaining + 7,
        "the pinned occupation deal no longer fills both hands: {occupations:?}"
    );
    hands[0].extend(occupations[..remaining].iter().map(|id| (*id).to_owned()));
    hands[1].extend(
        occupations[remaining..remaining + 7]
            .iter()
            .map(|id| (*id).to_owned()),
    );
    hands[0].extend(FIXTURE_MINORS[..7].iter().map(|id| (*id).to_owned()));
    hands[1].extend(FIXTURE_MINORS[7..14].iter().map(|id| (*id).to_owned()));
    let mut game = Game::with_cards_and_hands_with_start_player(
        config(2, 0xA108, false),
        set,
        hands.to_vec(),
        0,
    )
    .expect("real A108 dealt to seat zero");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A108".to_owned(),
        },
    })
    .unwrap();
    game
}

fn web_session_for(game: &Game) -> agricola_re_ai::web::Session {
    let save = serde_json::json!({
        "format":"agricola-web-save", "schema_version":1,
        "game":serde_json::from_str::<serde_json::Value>(&game.save_json().unwrap()).unwrap(),
    });
    let mut session = agricola_re_ai::web::Session::new(game.config.clone()).unwrap();
    session.import_save(&save).unwrap();
    session
}

/// Restore a web session from a full save (including session/clock state).
/// Used for save/load roundtrip tests.
fn web_session_from_save(save: &serde_json::Value) -> agricola_re_ai::web::Session {
    let mut session = agricola_re_ai::web::Session::new(
        serde_json::from_value(save["game"]["config"].clone()).unwrap(),
    )
    .unwrap();
    session.import_save(save).unwrap();
    session
}

/// A production card, played through Lessons, stops the normal Web turn
/// before the optional exchange instead of silently declining it.
#[test]
fn web_a108_owner_choices_are_not_defaulted_and_replay() {
    use serde_json::json;

    let mut game = web_a108_game();
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();

    // The web stages the exchange on an uncommitted clone and refuses to save
    // while that staged choice is pending (`Session::save_block_reason`), so
    // the supply at the offer cannot be exported. Replay the same engine pause
    // headlessly instead: the session imports this state verbatim and stages
    // Forest through the identical `apply_with_decisions` call, so the staged
    // game at the offer equals this twin (Forest's own payout included).
    let mut pause_game = game.clone();
    let paused = pause_game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest use must be legal");
    assert!(
        matches!(paused, Transition::Paused(_)),
        "A108 must offer the exchange after the round-1 Forest use"
    );
    let pause_wood = u64::from(pause_game.public.players[0].supply.wood);
    let pause_food = u64::from(pause_game.public.players[0].supply.food);

    for accept in [false, true] {
        let mut session = web_session_for(&game);
        let before = session.export_save().unwrap();
        let work = json!({"space": Space::Forest, "detail": Detail::None});
        session.play(&work).unwrap();
        let cancelled_id = session.view()["decision"]["decision_id"].as_u64().unwrap();
        session
            .resolve_decision(&json!({"decision_id":cancelled_id,"cancel":true}))
            .unwrap();
        assert_eq!(session.export_save().unwrap(), before);
        session.play(&work).unwrap();
        let offered = session.view();
        let choice = &offered["decision"];
        assert_eq!(choice["source_card"], "A108", "Web must not auto-decline");
        assert_eq!(choice["type"], "a108_exchange");
        let id = choice["decision_id"].as_u64().unwrap();
        assert_ne!(id, cancelled_id);
        assert!(session
            .resolve_decision(&json!({"decision_id":cancelled_id,"a108_exchange":accept}))
            .is_err());
        assert_eq!(session.view(), offered);
        // Measure the exchange from the pause, not from the pre-work snapshot:
        // `resolve_decision` also runs `advance_cpu`, so everything after the
        // decision follows the CPU's later choices rather than this card.
        session
            .resolve_decision(&json!({"decision_id":id,"a108_exchange":accept}))
            .unwrap();
        let saved = session.export_save().unwrap();
        assert!(
            saved["game"]["log"]["events"]
                .as_array()
                .unwrap()
                .iter()
                .any(|event| {
                    let resolution = &event["payload"]["PendingResolution"]["resolution"];
                    event["kind"] == "pending_resolution"
                        && event["player"] == 0
                        && resolution["kind"] == "custom"
                        && resolution["payload"]["confirmed"] == accept
                }),
            "the owner answer must be logged"
        );
        let resumed = Game::load_json(&saved["game"].to_string()).unwrap();
        let player = &resumed.public.players[0];
        assert_eq!(
            u64::from(player.supply.food),
            pause_food + if accept { 2 } else { 0 }
        );
        assert_eq!(
            u64::from(player.supply.wood),
            pause_wood - u64::from(accept)
        );
        // The exchanged wood's destination (back onto the space) is pinned by
        // `a108_forest_round1_exchange_returns_wood_to_space` and
        // `a108_normal_copse_exchange_returns_wood_to_space`. Reading the
        // accumulation here would describe the CPU's later round instead of
        // this decision.
        assert_eq!(web_session_from_save(&saved).export_save().unwrap(), saved);
    }
}

fn web_a108_r4_before_forest() -> Game {
    let mut game = web_a108_game();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::None,
    })
    .unwrap();
    for _ in 0..13 {
        if game.public.round == 4 && game.public.workers_placed.iter().sum::<u8>() == 3 {
            break;
        }
        let space = [
            Space::GrainSeeds,
            Space::ReedBank,
            Space::ClayPit,
            Space::DayLaborer,
        ]
        .into_iter()
        .find(|space| game.available_spaces().contains(space))
        .unwrap();
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    game
}

#[test]
fn web_a108_final_worker_exchanges_before_manual_feeding() {
    use agricola_re_ai::breeding::BreedingPlan;
    use agricola_re_ai::harvest::FeedingPlan;
    use serde_json::json;

    let game = web_a108_r4_before_forest();
    let mut controls = Vec::new();
    for accept in [false, true] {
        let mut session = web_session_for(&game);
        session
            .play(&json!({"space":Space::Forest,"detail":Detail::None}))
            .unwrap();
        let choice = session.view();
        assert_eq!(choice["decision"]["source_card"], "A108");
        assert!(choice["harvest"].is_null());
        session
            .resolve_decision(&json!({
                "decision_id":choice["decision"]["decision_id"],"a108_exchange":accept
            }))
            .unwrap();
        let feeding = session.view();
        assert!(feeding["decision"].is_null());
        assert_eq!(feeding["harvest"]["phase"], "feeding");
        let resources = &feeding["harvest"]["preview"]["players"][0]["supply"];
        controls.push((
            resources["wood"].as_u64().unwrap(),
            resources["food"].as_u64().unwrap(),
        ));
        session
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        assert_eq!(session.view()["harvest"]["phase"], "breeding");
        let plan = BreedingPlan {
            births: Vec::new(),
            before_birth: None,
            e090_plows: 0,
        };
        session.harvest(&json!({"breeding":plan})).unwrap();
        let saved = session.export_save().unwrap();
        let resumed = Game::load_json(&saved["game"].to_string()).unwrap();
        assert_eq!(resumed.public.round, 5);
        assert_eq!(web_session_from_save(&saved).export_save().unwrap(), saved);
    }
    assert_eq!(controls[0].0, controls[1].0 + 1);
    assert_eq!(controls[0].1 + 2, controls[1].1);
}

#[test]
fn web_a108_does_not_skip_a115_mandatory_sow_in_either_order() {
    use agricola_re_ai::model::{Crop, Tile};
    use serde_json::json;

    let mut game = web_game_with_mushroom(Some("A115"));
    for (space, detail) in [
        (Space::DayLaborer, Detail::None),
        (Space::Farmland, Detail::Plow { cell: 2 }),
        (Space::Fishing, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A115".into(),
            },
        ),
        (Space::DayLaborer, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Fishing, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.grain, 1);
    for exchange_first in [true, false] {
        let mut session = web_session_for(&game);
        session
            .play(&json!({"space":Space::Forest,"detail":Detail::None}))
            .unwrap();
        let offer = session.view();
        if offer["decision"]["type"] == "a108_trigger_order" {
            let options = offer["decision"]["cards"].as_array().unwrap();
            assert_eq!(options.len(), 2);
            let exchange = options.iter().position(|x| x == "A108").unwrap();
            let sow = options.iter().position(|x| x == "A115").unwrap();
            let order = if exchange_first {
                [exchange, sow]
            } else {
                [sow, exchange]
            };
            session
                .resolve_decision(&json!({
                    "decision_id":offer["decision"]["decision_id"], "order":order,
                }))
                .unwrap();
        }
        let choice = session.view();
        assert_eq!(choice["decision"]["type"], "a108_exchange");
        session
            .resolve_decision(&json!({
                "decision_id":choice["decision"]["decision_id"], "a108_exchange":true,
            }))
            .unwrap();
        let save = session.export_save().unwrap();
        let resumed = Game::load_json(&save["game"].to_string()).unwrap();
        let p = &resumed.public.players[0];
        assert_eq!(p.supply.food, game.public.players[0].supply.food + 2);
        assert_eq!(p.supply.grain, 0);
        assert!(matches!(
            p.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        ));
        assert_eq!(web_session_from_save(&save).export_save().unwrap(), save);
    }
}

#[test]
fn web_a108_keeps_a091_paid_plow_optional_in_the_same_work() {
    use serde_json::json;

    let mut game = web_game_with_mushroom(Some("A091"));
    for (space, detail) in [
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A091".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    assert!(game.public.players[0].supply.food >= 3);

    for mushroom_first in [true, false] {
        for plow in [true, false] {
            let mut session = web_session_for(&game);
            session
                .play(&json!({"space":Space::Forest,"detail":Detail::None}))
                .unwrap();
            let order_offer = session.view();
            let displayed = &order_offer["decision"];
            assert_eq!(displayed["type"], "a108_trigger_order");
            let cards = displayed["cards"].as_array().unwrap();
            let mushroom = cards.iter().position(|x| x == "A108").unwrap();
            let shifter = cards.iter().position(|x| x == "A091").unwrap();
            let order = if mushroom_first {
                [mushroom, shifter]
            } else {
                [shifter, mushroom]
            };
            session
                .resolve_decision(&json!({"decision_id":displayed["decision_id"],"order":order}))
                .unwrap();
            let kinds = if mushroom_first {
                ["a108_exchange", "a108_paired_plow"]
            } else {
                ["a108_paired_plow", "a108_exchange"]
            };
            for kind in kinds {
                let view = session.view();
                let decision = &view["decision"];
                assert_eq!(decision["type"], kind);
                let id = &decision["decision_id"];
                let answer = if kind == "a108_exchange" {
                    json!({"decision_id":id,"a108_exchange":true})
                } else {
                    assert_eq!(decision["food_cost"], 3);
                    let illegal = json!({"decision_id":id,"a108_plow_cell":45});
                    assert!(session.resolve_decision(&illegal).is_err());
                    assert_eq!(session.view(), view);
                    json!({"decision_id":id,"a108_plow_cell":if plow {decision["cells"][0].clone()} else {serde_json::Value::Null}})
                };
                session.resolve_decision(&answer).unwrap();
            }
            let saved = session.export_save().unwrap();
            let resumed = Game::load_json(&saved["game"].to_string()).unwrap();
            let owner = &resumed.public.players[0];
            assert_eq!(owner.farm_fields(), usize::from(plow));
            assert_eq!(
                owner.supply.food,
                game.public.players[0].supply.food + 2 - 3 * u32::from(plow)
            );
            assert_eq!(web_session_from_save(&saved).export_save().unwrap(), saved);
        }
    }
}

#[test]
#[ignore = "generates a synthetic browser fixture only when given an output path"]
fn generate_a108_browser_fixture() {
    let path = std::env::var("AGRICOLA_A108_BROWSER_FIXTURE").unwrap();
    let mut ordinary = web_a108_game();
    ordinary
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap();
    let final_work = web_a108_r4_before_forest();
    let fixture = serde_json::json!({
        "normal": web_session_for(&ordinary).export_save().unwrap().to_string(),
        "harvest": web_session_for(&final_work).export_save().unwrap().to_string(),
    });
    std::fs::write(path, fixture.to_string()).unwrap();
}
