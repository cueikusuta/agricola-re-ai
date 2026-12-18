//! E140 荷馬車の運転手 (Carter), E-deck occupation, printed text:
//!
//! > Next round, each time you use a building resource accumulation space,
//! > you also get 1 food for each building resource that you take from the
//! > space.
//!
//! The window is exactly one round: the round after the round in which the
//! card was played. Inside that window every use of Forest / Copse / Grove /
//! Clay Pit / Hollow / Reed Bank / Western or Eastern Quarry pays one food per
//! building resource that use actually took from the space.
//!
//! The tests come in two layers, following `tests/a140_shovel_bearer.rs`:
//!
//! * direct dispatcher cases pin the arithmetic and every boundary (the space
//!   set, the empty pile, non-building goods on the triggering space, the
//!   owner/actor split, a missing pre-action snapshot);
//! * engine cases play the card through the real `Lessons` action and use the
//!   spaces through `Game::apply`, then check save/load and replay never grant
//!   the food twice and that the window really closes.

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{
    building_resource_accumulation_spaces, card_set_for_game, verified_band_e_cards, CardKind,
    CardSet, CardState,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn e140_only_set() -> CardSet {
    CardSet {
        definitions: verified_band_e_cards()
            .into_iter()
            .filter(|card| card.id == "E140")
            .collect(),
    }
}

/// A player who already played E140 in `play_round`.
fn player_with_card(id: usize, play_round: u8) -> Player {
    let mut player = Player::new(id, 0);
    player.played_cards.push("E140".to_string());
    player
        .played_card_rounds
        .insert("E140".to_string(), play_round);
    player
}

/// Direct after-worker dispatch. `previous` is the actor's pre-action snapshot
/// (the supply before the space paid out) and `round` the round of the
/// placement.
fn dispatch(
    set: &CardSet,
    players: &mut [Player],
    actor: usize,
    space: Space,
    round: u8,
    previous: Option<Player>,
) {
    let mut cards = CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let mut well_mirror = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    dispatch_after_worker_with_previous(
        set,
        actor,
        space,
        None,
        &mut cards,
        players,
        &mut market,
        &mut well,
        round,
        actor,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut well_mirror,
        previous,
        None,
        None,
        0,
        Vec::new(),
    )
    .expect("dispatch_after_worker_with_previous must succeed");
}

// ---------------------------------------------------------------------------
// Definition
// ---------------------------------------------------------------------------

#[test]
fn e140_definition_matches_the_printed_card() {
    let set = e140_only_set();
    let card = set.definition("E140").expect("E140 must be defined");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "the occupation is free");
    assert_eq!(card.points, 0, "printed points are 0");
    assert_eq!(
        card.post_play,
        agricola_re_ai::cards::PostPlayDestination::PlayedArea
    );
    assert_eq!(
        card.effects,
        vec![
            agricola_re_ai::cards::CardEffect::AfterWorkerGainPerBuildingResourceTaken {
                amount_per_resource: 1
            }
        ]
    );
}

#[test]
fn e140_building_resource_accumulation_space_set_is_complete() {
    let spaces = building_resource_accumulation_spaces();
    for expected in [
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::ClayPit,
        Space::Hollow,
        Space::ReedBank,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ] {
        assert!(spaces.contains(&expected), "{expected:?} must be included");
    }
    assert_eq!(spaces.len(), 8, "no duplicates or stray spaces");
    // The Resource Market also pays a building material but is not an
    // accumulation space: its payout is a fixed transaction.
    assert!(!spaces.contains(&Space::ResourceMarket));
    for other in [
        Space::Farmland,
        Space::GrainSeeds,
        Space::VegetableSeeds,
        Space::Fishing,
        Space::DayLaborer,
        Space::MeetingPlace,
        Space::Lessons,
    ] {
        assert!(!spaces.contains(&other), "{other:?} must stay out");
    }
}

// ---------------------------------------------------------------------------
// Food arithmetic
// ---------------------------------------------------------------------------

#[test]
fn e140_pays_one_food_per_building_resource_taken() {
    let set = e140_only_set();
    for (space, good, pile) in [
        (Space::Forest, Good::Wood, 3u32),
        (Space::Copse, Good::Wood, 1),
        (Space::Grove, Good::Wood, 2),
        (Space::ClayPit, Good::Clay, 1),
        (Space::Hollow, Good::Clay, 2),
        (Space::ReedBank, Good::Reed, 1),
        (Space::WesternQuarry, Good::Stone, 1),
        (Space::EasternQuarry, Good::Stone, 1),
    ] {
        let mut players = vec![player_with_card(0, 1)];
        let previous = players[0].clone();
        players[0].supply.set(good, pile);
        dispatch(&set, &mut players, 0, space, 2, Some(previous));
        assert_eq!(
            players[0].supply.food, pile,
            "{space:?} pays food equal to the {good:?} taken"
        );
        assert_eq!(
            players[0].supply.get(good),
            pile,
            "the trigger grants only food"
        );
    }
}

#[test]
fn e140_empty_pile_pays_nothing() {
    let set = e140_only_set();
    let mut players = vec![player_with_card(0, 1)];
    let previous = players[0].clone();
    // Nothing taken: the supply is identical to the pre-action snapshot.
    dispatch(&set, &mut players, 0, Space::Forest, 2, Some(previous));
    assert_eq!(players[0].supply.food, 0);
}

#[test]
fn e140_counts_only_building_resources_from_the_space() {
    let set = e140_only_set();
    let mut players = vec![player_with_card(0, 1)];
    let previous = players[0].clone();
    // A building-resource space use that also paid 2 food and 1 grain: only
    // the 2 clay count.
    players[0].supply.set(Good::Clay, 2);
    players[0].supply.set(Good::Food, 2);
    players[0].supply.set(Good::Grain, 1);
    dispatch(&set, &mut players, 0, Space::ClayPit, 2, Some(previous));
    assert_eq!(players[0].supply.food, 4, "2 existing + 2 for the clay");
}

#[test]
fn e140_without_a_pre_action_snapshot_grants_nothing() {
    let set = e140_only_set();
    let mut players = vec![player_with_card(0, 1)];
    players[0].supply.set(Good::Wood, 4);
    dispatch(&set, &mut players, 0, Space::Forest, 2, None);
    assert_eq!(
        players[0].supply.food, 0,
        "the taken amount is unknowable, so the effect must stay dormant"
    );
}

// ---------------------------------------------------------------------------
// Round window
// ---------------------------------------------------------------------------

#[test]
fn e140_fires_only_in_the_round_after_the_play_round() {
    let set = e140_only_set();
    for (play_round, use_round, expected) in [
        (1u8, 1u8, 0u32), // same round: dormant
        (1, 2, 3),        // the printed window
        (1, 3, 0),        // one round later: closed
        (5, 5, 0),        // same round: dormant
        (5, 6, 3),        // window from a mid-game play
        (5, 7, 0),
        (13, 14, 3), // window in the last round
        (14, 14, 0), // round 14 play: no round after it
    ] {
        let mut players = vec![player_with_card(0, play_round)];
        let previous = players[0].clone();
        players[0].supply.set(Good::Wood, 3);
        dispatch(
            &set,
            &mut players,
            0,
            Space::Forest,
            use_round,
            Some(previous),
        );
        assert_eq!(
            players[0].supply.food, expected,
            "played round {play_round}, used round {use_round}"
        );
    }
}

#[test]
fn e140_a_card_without_a_recorded_play_round_stays_dormant() {
    let set = e140_only_set();
    let mut player = Player::new(0, 0);
    player.played_cards.push("E140".to_string());
    let mut players = vec![player];
    let previous = players[0].clone();
    players[0].supply.set(Good::Wood, 3);
    dispatch(&set, &mut players, 0, Space::Forest, 2, Some(previous));
    assert_eq!(players[0].supply.food, 0);
}

// ---------------------------------------------------------------------------
// Owner / actor / space boundaries
// ---------------------------------------------------------------------------

#[test]
fn e140_only_the_card_owner_benefits() {
    let set = e140_only_set();
    let mut players = vec![Player::new(0, 0), player_with_card(1, 1), Player::new(2, 0)];
    let previous = players[1].clone();
    players[1].supply.set(Good::Wood, 2);
    dispatch(&set, &mut players, 1, Space::Forest, 2, Some(previous));
    assert_eq!(players[1].supply.food, 2);
    assert_eq!(players[0].supply.food, 0, "non-owner never gains");
    assert_eq!(players[2].supply.food, 0, "non-owner never gains");
}

#[test]
fn e140_another_players_use_never_fires_it() {
    let set = e140_only_set();
    // Player 1 owns E140 but player 0 uses Forest.
    let mut players = vec![Player::new(0, 0), player_with_card(1, 1)];
    let previous = players[0].clone();
    players[0].supply.set(Good::Wood, 3);
    dispatch(&set, &mut players, 0, Space::Forest, 2, Some(previous));
    assert_eq!(players[0].supply.food, 0);
    assert_eq!(players[1].supply.food, 0);
}

#[test]
fn e140_non_building_spaces_never_fire() {
    let set = e140_only_set();
    for space in [
        Space::ResourceMarket,
        Space::DayLaborer,
        Space::Fishing,
        Space::MeetingPlace,
        Space::Farmland,
        Space::GrainSeeds,
        Space::VegetableSeeds,
        Space::Lessons,
        Space::TravelingPlayers,
    ] {
        let mut players = vec![player_with_card(0, 1)];
        let previous = players[0].clone();
        players[0].supply.set(Good::Wood, 3);
        players[0].supply.set(Good::Clay, 3);
        players[0].supply.set(Good::Reed, 3);
        players[0].supply.set(Good::Stone, 3);
        dispatch(&set, &mut players, 0, space, 2, Some(previous));
        assert_eq!(players[0].supply.food, 0, "{space:?} must not fire");
    }
}

// ---------------------------------------------------------------------------
// Engine end-to-end: play through Lessons, use spaces, save/load, replay
// ---------------------------------------------------------------------------

/// A two-player game whose log starts from explicit hands holding E140 for
/// player 0, with player 0 first. Building the game from explicit hands keeps
/// the recorded log honest, so save/load and replay work.
fn game_with_e140_in_hand() -> Game {
    let config = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let set = card_set_for_game(2, true);
    let base = Game::with_cards(config.clone(), set.clone()).expect("card pool game setup");
    // Hands are already balanced (seven cards of each kind), so E140 is
    // swapped in: it leaves whichever hand or the undealt pile holds it, and
    // an occupation from seat 0's hand goes the other way.
    let mut hands = base.cards.hands.clone();
    let mut e140_at: Option<(usize, usize)> = None;
    for (seat, hand) in hands.iter().enumerate() {
        if let Some(pos) = hand.iter().position(|id| id == "E140") {
            e140_at = Some((seat, pos));
        }
    }
    if let Some((seat, pos)) = e140_at {
        hands[seat].remove(pos);
    }
    if !hands[0].iter().any(|id| id == "E140") {
        let displaced = hands[0]
            .iter()
            .position(|id| {
                set.definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .expect("seat 0 holds an occupation");
        let card = hands[0].remove(displaced);
        hands[0].push("E140".to_string());
        match e140_at {
            Some((seat, _)) if seat != 0 => hands[seat].push(card),
            _ => {}
        }
    }
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("explicit-hand game setup")
}

fn play_e140(game: &mut Game) {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E140".to_string(),
        },
    })
    .expect("playing E140 through Lessons must succeed");
}

fn place(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|e| panic!("{space:?} placement failed: {e}"));
}

#[test]
fn e140_engine_play_records_the_play_round() {
    let mut game = game_with_e140_in_hand();
    play_e140(&mut game);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E140"));
    assert_eq!(
        game.public.players[0].played_card_rounds.get("E140"),
        Some(&1),
        "the play round is recorded in the same transaction"
    );
}

#[test]
fn e140_engine_next_round_pays_and_play_round_does_not() {
    let mut game = game_with_e140_in_hand();
    play_e140(&mut game);

    // Same round: the owner uses Forest and gets no food.
    place(&mut game, Space::DayLaborer); // player 1
    let wood_before = game.public.players[0].supply.wood;
    let food_before = game.public.players[0].supply.food;
    place(&mut game, Space::Forest); // player 0, still round 1
    assert!(
        game.public.players[0].supply.wood > wood_before,
        "the test needs a non-empty Forest pile"
    );
    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "the play round is outside the window"
    );

    // Finish round 1 (player 1 places, player 0 places, player 1 places).
    let mut steps = 0;
    while game.public.round == 1 {
        steps += 1;
        assert!(steps < 10, "round 1 must end");
        let space = [
            Space::Fishing,
            Space::DayLaborer,
            Space::MeetingPlace,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|s| !game.public.used.contains(s))
        .expect("a free fallback space");
        place(&mut game, space);
    }
    assert_eq!(game.public.round, 2);

    // Round 2: the window is open.
    assert_eq!(game.public.active_player, 0, "player 0 opens round 2");
    let clay_before = game.public.players[0].supply.clay;
    let food_before = game.public.players[0].supply.food;
    place(&mut game, Space::ClayPit);
    let taken = game.public.players[0].supply.clay - clay_before;
    assert!(taken > 0, "Clay Pit must hand out clay");
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + taken,
        "round 2 pays one food per clay taken"
    );
}

#[test]
fn e140_engine_save_load_and_replay_do_not_grant_twice() {
    let mut game = game_with_e140_in_hand();
    play_e140(&mut game);
    // Finish round 1, then open round 2 (Copse accumulates a wood pile there).
    place(&mut game, Space::DayLaborer); // player 1
    place(&mut game, Space::Fishing); // player 0
                                      // Grain Seeds does not move the starting-player marker, so player 0
                                      // still opens round 2 (Meeting Place would hand the marker to player 1).
    place(&mut game, Space::GrainSeeds); // player 1 closes round 1
    assert_eq!(game.public.round, 2, "round 2 opens");
    assert_eq!(game.public.active_player, 0, "player 0 opens round 2");

    let json = game.save_json().expect("save");
    let mut loaded = Game::load_json(&json).expect("load");
    assert_eq!(
        loaded.public.players[0].played_card_rounds.get("E140"),
        Some(&1),
        "the play round survives a save/load round trip"
    );
    // Round 1 left the Forest alone, so its pile holds both rounds' wood.
    let pile = loaded
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    assert!(pile > 0, "the Forest pile must be non-empty in round 2");
    let wood_before = loaded.public.players[0].supply.wood;
    let food_before = loaded.public.players[0].supply.food;

    loaded
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest in round 2");
    let food_after_load = loaded.public.players[0].supply.food;
    // Round 2 is the first harvest round (round 4), so no feeding happened yet.
    let taken = loaded.public.players[0].supply.wood - wood_before;
    assert_eq!(taken, pile, "the Forest use takes its whole pile");
    assert_eq!(
        food_after_load,
        food_before + taken,
        "the loaded save pays exactly one food per wood taken"
    );

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest in round 2 on the original game");
    assert_eq!(
        game.public.players[0].supply.food, food_after_load,
        "a loaded save must behave exactly like the original"
    );

    let final_hash = loaded.state_hash();
    let final_food = loaded.public.players[0].supply.food;
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("logged actions replay");
    assert_eq!(replayed.state_hash(), final_hash, "replay stays identical");
    assert_eq!(
        replayed.public.players[0].supply.food, final_food,
        "replay must not re-grant the food"
    );
}

#[test]
fn e140_engine_third_round_is_outside_the_window() {
    let mut game = game_with_e140_in_hand();
    play_e140(&mut game);
    // Finish round 1 and round 2 through real placements (round 2 has no
    // harvest, so two more placements per seat).
    let fallback = [
        Space::DayLaborer,
        Space::Fishing,
        Space::MeetingPlace,
        Space::GrainSeeds,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
    ];
    let mut steps = 0;
    while game.public.round < 3 {
        steps += 1;
        assert!(steps < 20, "rounds 1-2 must complete");
        let space = fallback
            .into_iter()
            .find(|s| !game.public.used.contains(s))
            .expect("a free fallback space");
        place(&mut game, space);
    }
    assert_eq!(game.public.round, 3);

    let food_before = game.public.players[0].supply.food;
    // Use whatever building-resource space is still free in round 3 (the
    // fallback above may have consumed one).
    let target = [
        Space::ReedBank,
        Space::ClayPit,
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ]
    .into_iter()
    .find(|s| !game.public.used.contains(s));
    if let Some(space) = target {
        place(&mut game, space);
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "round 3 is outside the one-round window ({space:?})"
        );
    }
}

#[test]
fn e140_round_recorder_works_from_the_zone_layer() {
    // The granted-action resolvers in the engine play cards through the zone
    // layer too, so the recorder lives there: one call moves the card and
    // records the round atomically.
    use agricola_re_ai::card_zones::{play_from_hand_in_round, CardMoveCtx};
    use agricola_re_ai::cards::CardState;

    let set = e140_only_set();
    let mut cards = CardState {
        hands: vec![vec!["E140".to_string()], vec![]],
        undealt: vec![],
        discarded: BTreeMap::new(),
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    let mut market = vec![];
    {
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand_in_round(&mut ctx, 0, "E140", 6).expect("zone move");
    }
    assert!(cards.hands[0].is_empty());
    assert_eq!(players[0].played_cards, vec!["E140".to_string()]);
    assert_eq!(players[0].played_card_rounds.get("E140"), Some(&6));

    // A card without the recorder (plain play_from_hand) keeps no entry, so
    // the E140 trigger stays dormant instead of guessing.
    use agricola_re_ai::card_zones::play_from_hand;
    cards.hands[0].push("E140".to_string());
    players[0].played_cards.clear();
    players[0].played_card_rounds.clear();
    {
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "E140").expect("plain zone move");
    }
    assert!(players[0].played_card_rounds.is_empty());
    let _ = set;
}

#[test]
fn e140_play_round_state_stays_out_of_the_state_hash() {
    // The shared play-round ledger entry is bookkeeping for card triggers,
    // not public board state: it must neither change `state_hash` nor the
    // save bytes of a game that never uses it (the `card_field_tiles`
    // pattern).
    let mut game = game_with_e140_in_hand();
    let before = game.state_hash();
    let before_json = game.save_json().expect("save");
    game.public.players[0]
        .played_card_rounds
        .insert("E140".to_string(), 7);
    assert_eq!(
        game.state_hash(),
        before,
        "the play-round ledger must stay outside the v5 hash material"
    );
    // The save does carry it. `Game::load_json` cross-checks the ledger
    // against a replay of the logged actions, so a hand-inserted entry
    // cannot round-trip by design; the real round trip (play → save →
    // load → window still honoured) is asserted by
    // e140_engine_save_load_and_replay_do_not_grant_twice.
    let json = game.save_json().expect("save with ledger");
    assert!(
        json.contains("\"played_card_rounds\""),
        "the ledger entry must be serialized"
    );
    // A game that never records an entry keeps byte-identical save JSON apart
    // from the log's integrity stamp.
    game.public.players[0].played_card_rounds.clear();
    assert_eq!(
        game.save_json().expect("re-save"),
        before_json,
        "an empty ledger must not appear in the save"
    );
}

#[test]
fn e140_is_dealt_in_the_experimental_e_deck_pool() {
    for players in [2, 3, 4] {
        let set = card_set_for_game(players, true);
        assert!(
            set.definition("E140").is_some(),
            "E140 must be dealable at {players} players"
        );
    }
}
