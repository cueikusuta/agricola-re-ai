//! A158 台所の芸術家 (Culinary Artist) — canonical Web path, 4-player games.
//!
//! Printed text (ledger `card_text`; third-party BGA wiki `?p=3267`):
//! 「ほかのプレイヤーが累積スペース「小劇場」を使うたびに、あなたは小麦/羊/野菜1つを食料4/5/7に交換できる。」
//!
//! A158 remains pool-held (`has_unwired_gameplay_effect` and
//! `tests/unified_deal_pool.rs` are unchanged). Every fixture below obtains a
//! real 4-player game through the existing test-only dealing entry point
//! (`Game::with_cards_and_hands_with_start_player`) with A158 swapped into a
//! legal 7-card-per-seat partition, and every step is an ordinary legal engine
//! action: no supply, played-card, pending or hash injection.
//!
//! Coverage: the three printed exchanges from real supply/farm goods, decline,
//! unaffordable / unoffered / wrong-id / wrong-owner refusal, Forest and
//! owner-use negatives, the actor's independent Traveling Players food,
//! CPU-owner default separation, staged last-worker harvest, and save ->
//! reload -> event replay equality.

use super::replay::assert_session_replay;
use super::*;
use crate::cards::{card_set_for_game, verified_band_a_cards, CardKind};
use crate::model::{Config, Game, RoundCard};

/// Test-only controlled dealing of the held A158 definition into seat `owner`.
fn a158_dealt_game(owner: usize, seed: u64) -> Game {
    let mut set = card_set_for_game(4, true);
    assert!(
        set.definition("A158").is_none(),
        "A158 stays out of the normal 4-player deal pool"
    );
    let a158 = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A158")
        .expect("A158 definition is registered");
    set.definitions.push(a158);

    let mut occupations = vec!["A158".to_owned()];
    occupations.extend(
        set.definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "A158")
            .map(|card| card.id.clone()),
    );
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.len() >= 28 && minors.len() >= 28);
    // Move A158 into the owner's 7-occupation slice; the displaced card takes
    // its place so the hands remain a partition of the card set.
    occupations.swap(0, 7 * owner);
    let hands: Vec<Vec<String>> = (0..4)
        .map(|seat| {
            let mut hand = occupations[seat * 7..seat * 7 + 7].to_vec();
            hand.extend_from_slice(&minors[seat * 7..seat * 7 + 7]);
            hand
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("a legal 4-player deal carrying A158")
}

/// Spaces these fixtures reserve for scripted actions; filler turns must
/// never consume them (Traveling Players is the A158 trigger itself, and
/// MeetingPlace growth would change worker counts mid-script).
const RESERVED_SPACES: [Space; 8] = [
    Space::GrainSeeds,
    Space::FarmExpansion,
    Space::SheepMarket,
    Space::VegetableSeeds,
    Space::TravelingPlayers,
    Space::Lessons,
    Space::ExtraLessons,
    Space::MeetingPlace,
];

/// An ordinary, detail-free worker placement. Every player starts with two
/// family members, so a 4-player round needs eight filler placements and the
/// five basic takes run dry before the last seats move; candidates therefore
/// fall back to every other available space. Each candidate is tried on a
/// discarded clone with `Detail::None`, so spaces that need a detail (or that
/// would pause on an unrelated pending) are skipped, never forced.
fn plain_turn(game: &mut Game) {
    let seat = game.public.active_player;
    let available = game.available_spaces();
    let mut failures: Vec<String> = Vec::new();
    let mut candidates: Vec<Space> = vec![
        Space::Fishing,
        Space::DayLaborer,
        Space::ClayPit,
        Space::ReedBank,
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
        Space::ResourceMarket,
    ];
    for space in available.iter().copied() {
        if !candidates.contains(&space) {
            candidates.push(space);
        }
    }
    for space in candidates {
        if RESERVED_SPACES.contains(&space) {
            continue;
        }
        if !available.contains(&space) {
            failures.push(format!("{space:?}: not in available_spaces"));
            continue;
        }
        let mut trial = game.clone();
        match trial.apply(Action {
            space,
            detail: Detail::None,
        }) {
            Ok(()) => {
                *game = trial;
                return;
            }
            Err(error) => failures.push(format!("{space:?}: {error}")),
        }
    }
    panic!(
        "no ordinary legal space for seat {seat} in round {} (available: {available:?}; \
         used: {:?}; pending: {:?}; failures: {})",
        game.public.round,
        game.public.used,
        game.pending(),
        failures.join("; ")
    );
}

fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(
        game.public.active_player, seat,
        "seat {seat} must be to move"
    );
    assert!(
        game.available_spaces().contains(&space),
        "{space:?} must be available to seat {seat} in round {}",
        game.public.round
    );
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("{space:?} must be legal for seat {seat}: {error}"));
}

/// Play seat 0's worker in the current round, after plain turns for any seats
/// that precede seat 0 in this round's turn order.
fn owner_work(game: &mut Game, space: Space, detail: Detail) {
    while game.public.active_player != 0 {
        plain_turn(game);
    }
    work(game, 0, space, detail);
}

/// Advance ordinary turns until a fresh round opens with seat 0 first and no
/// worker placed yet, so seat 1 (the other player) acts immediately after the
/// owner's final setup action.
fn advance_to_seat0_round(game: &mut Game) {
    loop {
        if game.public.active_player == 0 && game.public.workers_placed[0] == 0 {
            return;
        }
        plain_turn(game);
    }
}

/// Like [`advance_to_seat0_round`], but also waits until `space` is revealed
/// (round-card spaces such as SheepMarket appear in stage order by seed).
fn advance_to_seat0_round_with(game: &mut Game, space: Space) {
    loop {
        if game.public.active_player == 0
            && game.public.workers_placed[0] == 0
            && game.available_spaces().contains(&space)
        {
            return;
        }
        plain_turn(game);
    }
}

/// Seat 1 uses Traveling Players with `apply_with_decisions`, exposing the
/// engine's interrupt instead of auto-resolving its headless default.
fn other_traveling_players(game: &mut Game) -> crate::pending::Transition {
    assert_eq!(game.public.active_player, 1, "seat 1 must act next");
    assert!(game.available_spaces().contains(&Space::TravelingPlayers));
    game.apply_with_decisions(Action {
        space: Space::TravelingPlayers,
        detail: Detail::None,
    })
    .expect("another player's Traveling Players use is legal")
}

fn session_from_game(game: Game) -> Session {
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.pending = None;
    session
}

fn a158_offer_view(session: &Session) -> serde_json::Value {
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "a158_culinary_artist", "canonical view");
    assert_eq!(decision["source_card"], "A158");
    assert_eq!(decision["player"], 0, "the owner decides");
    assert_eq!(decision["actor"], 1, "seat 1 used Traveling Players");
    assert_eq!(decision["space"], "traveling_players");
    decision
}

fn a158_wheat_ready(seed: u64) -> Game {
    let mut game = a158_dealt_game(0, seed);
    owner_work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A158".into(),
        },
    );
    advance_to_seat0_round(&mut game);
    owner_work(&mut game, Space::GrainSeeds, Detail::None);
    assert!(game.public.players[0].supply.get(Good::Grain) >= 1);
    game
}

fn a158_sheep_ready(seed: u64) -> Game {
    let mut game = a158_dealt_game(0, seed);
    owner_work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A158".into(),
        },
    );
    owner_work(&mut game, Space::Forest, Detail::None);
    assert!(game.public.players[0].supply.get(Good::Wood) >= 2);
    owner_work(
        &mut game,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![12],
        },
    );
    advance_to_seat0_round_with(&mut game, Space::SheepMarket);
    let sheep_stock = game
        .public
        .animal_accumulations
        .get(&Space::SheepMarket)
        .copied()
        .unwrap_or(0);
    assert!(
        sheep_stock >= 1,
        "SheepMarket must stock at least one sheep"
    );
    let mut plan = crate::engine::AnimalPlan::discard_all(Animal::Sheep, sheep_stock - 1);
    plan.to_stables = vec![12];
    owner_work(&mut game, Space::SheepMarket, Detail::Animals(plan));
    assert!(
        game.public.players[0].animal_count(Animal::Sheep) >= 1,
        "SheepMarket must stock at least one sheep"
    );
    game
}

fn a158_vegetable_ready() -> Game {
    let seed = (1..=500)
        .find(|&seed| {
            let game = a158_dealt_game(0, seed);
            game.hidden_round_deck.iter().rev().nth(6) == Some(&RoundCard::VegetableSeeds)
        })
        .expect("a seed with an eighth-round VegetableSeeds reveal");
    let mut game = a158_dealt_game(0, seed);
    owner_work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A158".into(),
        },
    );
    while !game.public.revealed.contains(&RoundCard::VegetableSeeds)
        || game.public.active_player != 0
        || game.public.workers_placed[0] != 0
    {
        if game.public.active_player == 0 && game.public.workers_placed[0] == 0 {
            let space = if game.public.players[0].supply.get(Good::Food) < 4 {
                Space::Fishing
            } else {
                Space::DayLaborer
            };
            work(&mut game, 0, space, Detail::None);
        } else {
            plain_turn(&mut game);
        }
    }
    assert_eq!(game.public.round, 8, "VegetableSeeds reveals in round 8");
    owner_work(&mut game, Space::VegetableSeeds, Detail::None);
    assert!(game.public.players[0].supply.get(Good::Vegetable) >= 1);
    game
}

/// A158-wheat: 1 wheat from the owner's supply -> 4 food, while seat 1's own
/// Traveling Players food receipt is independent of the exchange.
#[test]
fn a158_web_wheat_exchange_matches_view_and_replays() {
    let mut game = a158_wheat_ready(158);
    let actor_food_before = game.public.players[1].supply.get(Good::Food);
    let transition = other_traveling_players(&mut game);
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));
    let mut session = session_from_game(game);
    let view = a158_offer_view(&session);
    let id = view["decision_id"].as_u64().unwrap();
    let wheat = view["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["choice"] == "wheat")
        .expect("the affordable wheat option is offered");
    assert_eq!(wheat["give"], "grain");
    assert_eq!(wheat["give_amount"], 1);
    assert_eq!(wheat["food"], 4);

    let owner_food_before = session.game.public.players[0].supply.get(Good::Food);
    let grain_before = session.game.public.players[0].supply.get(Good::Grain);
    session
        .resolve_decision(&json!({"decision_id": id, "a158_choice": "wheat"}))
        .expect("the wheat exchange is legal");
    let owner = &session.game.public.players[0];
    assert_eq!(owner.supply.get(Good::Grain), grain_before - 1);
    assert_eq!(owner.supply.get(Good::Food), owner_food_before + 4);
    assert!(
        session.game.public.players[1].supply.get(Good::Food) > actor_food_before,
        "the actor still collects their Traveling Players food"
    );
    assert!(
        session.game.pending().is_none(),
        "the exchange resolves before the next turn"
    );
    assert_session_replay(&mut session);
}

/// A158-sheep: 1 sheep from a legal farm location -> 5 food; the animal leaves
/// the farm (not the supply), the actor keeps their Traveling Players food,
/// and the exchange itself leaves every other seat's food untouched.
#[test]
fn a158_web_sheep_exchange_consumes_farm_animal() {
    let mut game = a158_sheep_ready(159);
    let actor_food_before_trigger = game.public.players[1].supply.get(Good::Food);
    let transition = other_traveling_players(&mut game);
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));
    assert!(
        game.public.players[1].supply.get(Good::Food) > actor_food_before_trigger,
        "the actor collects their Traveling Players food before the offer"
    );
    let other_food_at_offer: Vec<u32> = (1..4)
        .map(|seat| game.public.players[seat].supply.get(Good::Food))
        .collect();
    let mut session = session_from_game(game);
    let view = a158_offer_view(&session);
    let id = view["decision_id"].as_u64().unwrap();
    let sheep = view["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["choice"] == "sheep")
        .expect("the affordable sheep option is offered");
    assert_eq!(sheep["give"], "sheep");
    assert_eq!(sheep["food"], 5);

    let owner_food_before = session.game.public.players[0].supply.get(Good::Food);
    let sheep_before = session.game.public.players[0].animal_count(Animal::Sheep);
    assert!(sheep_before >= 1, "the offered sheep is really on the farm");
    // Session resolution also advances CPU seats, so isolate the exchange on
    // a clone to prove that no other seat pays or receives it.
    let mut isolated_game = session.game.clone();
    session
        .resolve_decision(&json!({"decision_id": id, "a158_choice": "sheep"}))
        .expect("the sheep exchange is legal");
    assert_eq!(
        session.game.public.players[0].animal_count(Animal::Sheep),
        sheep_before - 1,
        "exactly one sheep leaves the farm"
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        owner_food_before + 5
    );
    isolated_game
        .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: json!({"choice": "sheep"}),
        })
        .expect("the isolated sheep exchange settles");
    assert_eq!(
        isolated_game.public.players[0].animal_count(Animal::Sheep),
        sheep_before - 1
    );
    assert_eq!(
        isolated_game.public.players[0].supply.get(Good::Food),
        owner_food_before + 5
    );
    for seat in 1..4 {
        assert_eq!(
            isolated_game.public.players[seat].supply.get(Good::Food),
            other_food_at_offer[seat - 1],
            "seat {seat} does not pay or receive the exchange"
        );
    }
    assert_session_replay(&mut session);
}

/// A158-vegetable: 1 vegetable from the owner's supply -> 7 food.
#[test]
fn a158_web_vegetable_exchange_matches_view() {
    let mut game = a158_vegetable_ready();
    let transition = other_traveling_players(&mut game);
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));
    let mut session = session_from_game(game);
    let view = a158_offer_view(&session);
    let id = view["decision_id"].as_u64().unwrap();
    let vegetable = view["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["choice"] == "vegetable")
        .expect("the affordable vegetable option is offered");
    assert_eq!(vegetable["give"], "vegetable");
    assert_eq!(vegetable["food"], 7);

    let owner_food_before = session.game.public.players[0].supply.get(Good::Food);
    let veg_before = session.game.public.players[0].supply.get(Good::Vegetable);
    session
        .resolve_decision(&json!({"decision_id": id, "a158_choice": "vegetable"}))
        .expect("the vegetable exchange is legal");
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Vegetable),
        veg_before - 1
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        owner_food_before + 7
    );
    assert_session_replay(&mut session);
}

/// A158-declined: declining keeps the good; the actor's own food is unchanged
/// by the decline and the next turn proceeds normally.
#[test]
fn a158_web_decline_keeps_good_and_advances_turn() {
    let mut game = a158_wheat_ready(160);
    let actor_food_before = game.public.players[1].supply.get(Good::Food);
    let transition = other_traveling_players(&mut game);
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));
    let mut session = session_from_game(game);
    let id = session.view()["decision"]["decision_id"].as_u64().unwrap();
    let owner_food_before = session.game.public.players[0].supply.get(Good::Food);
    let grain_before = session.game.public.players[0].supply.get(Good::Grain);
    session
        .resolve_decision(&json!({"decision_id": id, "a158_choice": null}))
        .expect("declining is legal");
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Grain),
        grain_before
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        owner_food_before
    );
    assert!(
        session.game.public.players[1].supply.get(Good::Food) > actor_food_before,
        "declining does not deny the actor's Traveling Players food"
    );
    assert!(session.game.pending().is_none());
    assert_session_replay(&mut session);
}

/// A158-missing-good (不足) and invalid answers: no affordable option means no
/// offer at all; unoffered keys, unknown values and a stale decision_id are
/// rejected while the real offer stays live and atomic.
#[test]
fn a158_web_unaffordable_and_invalid_answers_are_refused() {
    // No grain/sheep/vegetable: A158 opens no decision, but the actor takes
    // their Traveling Players food normally.
    let mut bare = a158_dealt_game(0, 161);
    owner_work(
        &mut bare,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A158".into(),
        },
    );
    advance_to_seat0_round(&mut bare);
    work(&mut bare, 0, Space::DayLaborer, Detail::None);
    assert_eq!(bare.public.players[0].supply.get(Good::Grain), 0);
    assert_eq!(bare.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(bare.public.players[0].supply.get(Good::Vegetable), 0);
    let actor_food_before = bare.public.players[1].supply.get(Good::Food);
    assert!(matches!(
        other_traveling_players(&mut bare),
        crate::pending::Transition::Completed
    ));
    assert!(bare.pending().is_none());
    assert!(bare.public.players[1].supply.get(Good::Food) > actor_food_before);

    // Wheat affordable only: sheep/vegetable are not offered and are refused.
    let mut game = a158_wheat_ready(162);
    assert!(matches!(
        other_traveling_players(&mut game),
        crate::pending::Transition::Paused(_)
    ));
    let mut session = session_from_game(game);
    let view = a158_offer_view(&session);
    let id = view["decision_id"].as_u64().unwrap();
    let options = view["options"].as_array().unwrap();
    assert_eq!(options.len(), 1);
    assert_eq!(options[0]["choice"], "wheat");
    let grain_before = session.game.public.players[0].supply.get(Good::Grain);
    let food_before = session.game.public.players[0].supply.get(Good::Food);
    for key in ["sheep", "vegetable", "grain", "wheat,vegetable", ""] {
        assert!(
            session
                .resolve_decision(&json!({"decision_id": id, "a158_choice": key}))
                .is_err(),
            "unoffered choice {key:?} must be refused"
        );
    }
    assert!(
        session
            .resolve_decision(&json!({"decision_id": id + 99, "a158_choice": "wheat"}))
            .is_err(),
        "a stale decision_id must be refused"
    );
    assert!(
        session
            .resolve_decision(&json!({"decision_id": id, "a158_choice": 4}))
            .is_err(),
        "a numeric choice must be refused"
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Grain),
        grain_before
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        food_before
    );
    assert!(session.game.has_pending(), "the real offer stays live");

    session
        .resolve_decision(&json!({"decision_id": id, "a158_choice": "wheat"}))
        .expect("the live offer still settles");
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Grain),
        grain_before - 1
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        food_before + 4
    );
}

/// A158-not-triggered / A158-other-space: the owner's own Traveling Players
/// use and any other space (including Forest) never offer the exchange.
/// Actions are applied with decisions exposed so a spurious pause would fail
/// the `Completed` assertion directly; the canonical Web view is checked on
/// the resulting state without advancing any CPU seat.
#[test]
fn a158_web_forest_and_owner_use_do_not_trigger() {
    let mut game = a158_wheat_ready(163);
    advance_to_seat0_round(&mut game);
    assert_eq!(game.public.active_player, 0);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest is a legal owner action");
    assert!(matches!(transition, crate::pending::Transition::Completed));
    assert!(game.pending().is_none());
    let session = session_from_game(game.clone());
    assert!(
        session.view()["decision"].is_null(),
        "Forest must not trigger A158"
    );

    // Owner uses Traveling Players themselves in a new seat-0-first round.
    advance_to_seat0_round(&mut game);
    assert_eq!(game.public.active_player, 0);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("the owner's own Traveling Players use is legal");
    assert!(matches!(transition, crate::pending::Transition::Completed));
    assert!(game.pending().is_none());
    let session = session_from_game(game);
    assert!(
        session.view()["decision"].is_null(),
        "the owner's own use must not trigger A158"
    );

    // Fresh game: seat 1's Traveling Players use does trigger.
    let mut triggered = a158_wheat_ready(163);
    assert!(matches!(
        other_traveling_players(&mut triggered),
        crate::pending::Transition::Paused(_)
    ));
}

/// CPU ownership separation: when a CPU seat owns A158, its offer is answered
/// by the deterministic CPU decline default (never by the human's input), and
/// the human's own Traveling Players action proceeds to the next turn.
#[test]
fn a158_web_cpu_owner_default_is_separate_from_human_choice() {
    let mut game = a158_dealt_game(1, 164);
    // Seat 1 owns A158: play it on its own Lessons turn in round 1, then take
    // GrainSeeds in a later round, then let the human use Traveling Players.
    while game.public.active_player != 1 {
        plain_turn(&mut game);
    }
    work(
        &mut game,
        1,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A158".into(),
        },
    );
    // Advance to a round where seat 1 acts before seat 0's next turn.
    loop {
        if game.public.active_player == 1 && game.public.workers_placed[1] == 0 {
            break;
        }
        plain_turn(&mut game);
    }
    work(&mut game, 1, Space::GrainSeeds, Detail::None);
    assert!(game.public.players[1].supply.get(Good::Grain) >= 1);
    // Finish the remaining seats so the human (seat 0) moves next.
    while game.public.active_player != 0 {
        plain_turn(&mut game);
    }
    // Seat 0 (human) now uses Traveling Players through the canonical Session.
    assert_eq!(game.public.active_player, 0);
    assert!(game.available_spaces().contains(&Space::TravelingPlayers));
    let mut session = session_from_game(game);
    session
        .play(&json!({"space": Space::TravelingPlayers, "detail": Detail::None}))
        .expect("the human's Traveling Players action is legal");
    assert!(
        session.view()["decision"].is_null(),
        "the human must not be offered the CPU's A158 choice"
    );
    assert!(session.game.pending().is_none());
    assert_eq!(
        session.game.public.players[1].supply.get(Good::Grain),
        1,
        "the CPU owner declined rather than spending its grain"
    );
    assert_eq!(
        session.game.public.active_player, 0,
        "the human's next turn opens"
    );
    assert_session_replay(&mut session);
}

/// Save -> reload -> answer -> replay: the live A158 offer and its settlement
/// must produce identical public state and state hash on both sessions.
#[test]
fn a158_web_offer_survives_save_reload_and_event_replay() {
    let mut game = a158_wheat_ready(165);
    assert!(matches!(
        other_traveling_players(&mut game),
        crate::pending::Transition::Paused(_)
    ));
    let mut session = session_from_game(game);
    let decision = a158_offer_view(&session);
    let id = decision["decision_id"].as_u64().unwrap();

    let save = session
        .export_save()
        .expect("a live A158 offer must be savable");
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&save).expect("the save must reload");
    assert_eq!(restored.view()["decision"], decision);
    assert_eq!(restored.game.state_hash(), session.game.state_hash());

    restored
        .resolve_decision(&json!({"decision_id": id, "a158_choice": "wheat"}))
        .expect("the reloaded offer settles");
    session
        .resolve_decision(&json!({"decision_id": id, "a158_choice": "wheat"}))
        .expect("the live offer settles");
    assert_eq!(restored.game.public, session.game.public);
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
    assert_session_replay(&mut restored);
}

/// Last worker of a harvest round: the owner's A158 choice must be staged
/// ahead of feeding/breeding, and the feed still happens afterwards.
#[test]
fn a158_web_last_worker_offer_precedes_harvest_feeding() {
    let mut game = a158_wheat_ready(166);
    // Rotate ordinary turns until seat 1's placement is the round's last
    // worker. With equal two-person quotas the last seat is the one before
    // the round's start player, so seat 2 takes MeetingPlace in round 3 to
    // start round 4. The engine's own harvest forecast is the stop condition.
    while !(game.public.active_player == 1 && game.will_harvest_after_work()) {
        if game.public.round == 3
            && game.public.active_player == 2
            && game.available_spaces().contains(&Space::MeetingPlace)
        {
            work(&mut game, 2, Space::MeetingPlace, Detail::None);
        } else {
            plain_turn(&mut game);
        }
    }
    assert_eq!(game.public.active_player, 1);
    assert!(
        game.will_harvest_after_work(),
        "seat 1 is the last worker of a harvest round"
    );
    let transition = other_traveling_players(&mut game);
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));

    let mut session = session_from_game(game);
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "a158_culinary_artist");
    let id = offer["decision_id"].as_u64().unwrap();
    let owner_food_before = session.game.public.players[0].supply.get(Good::Food);
    let grain_before = session.game.public.players[0].supply.get(Good::Grain);
    // Feeding runs immediately after the staged exchange: with no cooking
    // improvement or convertible stock in this fixture the owner pays
    // min(food, 2 per family member) and any remainder becomes begging.
    let owed = 2 * session.game.public.players[0].family as u32;
    assert_eq!(session.game.public.players[0].newborns, 0);
    session
        .resolve_decision(&json!({"decision_id": id, "a158_choice": "wheat"}))
        .expect("the staged last-worker exchange settles");
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Grain),
        grain_before - 1
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Food),
        (owner_food_before + 4).saturating_sub(owed),
        "the exchange applies exactly once, then feeding deducts the owed food"
    );
    assert!(
        session.game.public.round > 4,
        "feeding and the next round complete after the answer"
    );
    assert_session_replay(&mut session);
}
