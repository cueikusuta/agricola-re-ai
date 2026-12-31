//! C154 双子の研究者 (Twin Researcher) — Web canonical path.
//!
//! Spec: `data/bga-card-specs/C154.json`; contract cases
//! `data/bga-card-tests/C154.json`. The card reads: each time the owner uses
//! one of the accumulation spaces for the same type of good that contained
//! exactly the same number of goods, they may buy 1 bonus point for 1 food.
//!
//! These tests drive the printed effect from the ordinary Web entry point
//! (`Session::view` / `Session::play` / `Session::resolve_decision`), not from
//! a direct effect call and not from injected accumulation values:
//!
//! * a real 4-player card deal carries C154 in the owner's hand,
//! * the owner plays it through Lessons,
//! * rounds 1-2 are played out with real worker placements for all four
//!   seats, and
//! * a 4-player board accumulates 3 wood on Forest, 1 on Copse and 2 on Grove
//!   every round, so emptying Copse in round 1 and Grove in round 2 leaves
//!   Copse == Grove == 2 (equal count, same good) when round 3 opens. Forest
//!   stays untouched at 9, so the pair is the one the printed text names and
//!   the space the owner then uses is emptied by that take. That is the
//!   `snapshot: before_event` reading of the spec: a post-take comparison
//!   would see 0 against 2 and stay dormant.
//!
//! Contract cases covered here: C154-normal, C154-offer-created,
//! C154-pre-take-snapshot, C154-decline, C154-zero-food, C154-other-player.
//! C154-no-pair / -empty-pair / -type-mismatch / -non-accumulation-space /
//! -three-way-tie stay pinned by the effect-level tests in
//! `tests/c154_twin_researcher.rs` (a three-way equal count of the same good
//! needs six rounds of full play, which no bounded Web fixture reaches).

use super::replay::assert_session_replay;
use super::*;
use crate::cards::{card_set_for_game, CardKind};

const C154_SEED: u64 = 154;

/// A 4-player card game dealt with C154 in `owner`'s occupation hand.
fn c154_dealt_game(owner: usize) -> Game {
    let set = card_set_for_game(4, true);
    assert!(
        set.definition("C154").is_some(),
        "C154 is a 4-player card and must be in the 4-player pool"
    );
    let mut occupations: Vec<String> = vec!["C154".to_owned()];
    occupations.extend(
        set.definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "C154")
            .map(|card| card.id.clone()),
    );
    // C154 opens the roster; moving it into the owner's slice of the deal
    // keeps the seven-card hands a partition of the pool.
    occupations.swap(0, 7 * owner);
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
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
            seed: C154_SEED,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("a real 4-player card deal with C154 dealt to the owner")
}

fn acc(game: &Game, space: Space) -> u32 {
    game.public.accumulations.get(&space).copied().unwrap_or(0)
}

fn use_space(game: &mut Game, seat: usize, space: Space) {
    assert_eq!(
        game.public.active_player, seat,
        "seat {seat} must be to move before {space:?}"
    );
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|error| panic!("{space:?} must be legal for seat {seat}: {error}"));
}

/// Play one worker. `Lessons` plays the dealt C154 (only the owner ever uses
/// it in these scripts); every other space is a plain take.
fn place(game: &mut Game, seat: usize, space: Space) {
    if space == Space::Lessons {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::PlayOccupation {
                card_id: "C154".to_owned(),
            },
        })
        .expect("Lessons must accept the dealt occupation");
        assert!(
            game.public.players[seat]
                .played_cards
                .iter()
                .any(|id| id == "C154"),
            "C154 must reach the owner's played area through Lessons"
        );
    } else {
        use_space(game, seat, space);
    }
}

/// Round 1 in turn order (0,1,2,3,0,1,2,3): the owner plays C154 on Lessons,
/// seat 0 empties the 1-wood Copse, and Forest/Grove are left untouched.
/// Round 1 has no harvest, so the round ends on the eighth placement.
fn play_round_one(game: &mut Game, owner: usize) {
    let opening = if owner == 0 {
        [
            Space::Lessons,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
        ]
    } else {
        [
            Space::ClayPit,
            Space::Lessons,
            Space::ReedBank,
            Space::Fishing,
        ]
    };
    for (seat, space) in opening.into_iter().enumerate() {
        place(game, seat, space);
    }
    for (seat, space) in [
        Space::Copse,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .enumerate()
    {
        place(game, seat, space);
    }
    assert_eq!(game.public.round, 2, "round 1 ends without a harvest");
    assert_eq!(game.public.active_player, 0);
}

/// Round 2 in turn order: seat 0 empties Grove (4 wood), nobody revisits
/// Copse, and round 2 also ends without a harvest.
fn play_round_two(game: &mut Game) {
    for (seat, space) in [
        Space::Grove,
        Space::Hollow,
        Space::ResourceMarket,
        Space::Fishing,
    ]
    .into_iter()
    .enumerate()
    {
        use_space(game, seat, space);
    }
    for (seat, space) in [
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .enumerate()
    {
        use_space(game, seat, space);
    }
    assert_eq!(game.public.round, 3, "round 2 ends without a harvest");
    assert_eq!(game.public.active_player, 0);
}

/// A 4-player game advanced to the opening of round 3 by real play, with
/// Copse == Grove == 2 wood before the round-3 take. The owner keeps the two
/// food every start player is dealt and gains none in rounds 1-2, so the
/// printed purchase stays affordable.
fn c154_natural_pair(owner: usize) -> Game {
    let mut game = c154_dealt_game(owner);
    assert_eq!(game.public.round, 1);
    assert_eq!(acc(&game, Space::Forest), 3, "4-player Forest starts at 3");
    assert_eq!(acc(&game, Space::Copse), 1, "4-player Copse starts at 1");
    assert_eq!(acc(&game, Space::Grove), 2, "4-player Grove starts at 2");
    play_round_one(&mut game, owner);
    play_round_two(&mut game);
    assert_eq!(acc(&game, Space::Forest), 9, "Forest was never used");
    assert_eq!(acc(&game, Space::Copse), 2, "Copse was emptied in round 1");
    assert_eq!(acc(&game, Space::Grove), 2, "Grove was emptied in round 2");
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "the start player's dealt food is untouched"
    );
    game
}

fn session_from_game(game: Game) -> Session {
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.pending = None;
    session
}

/// Assert the Web presents C154's printed purchase and return its id.
fn c154_offer(decision: &Value) -> u64 {
    assert_eq!(
        decision["type"], "after_worker_optional",
        "the Web must present C154's printed purchase, got {decision}"
    );
    assert_eq!(decision["source_card"], "C154");
    assert_eq!(decision["action"], "buy_bonus_point");
    assert_eq!(decision["cost_good"], json!("food"));
    assert_eq!(decision["cost_amount"], json!(1));
    assert_eq!(decision["points"], json!(1));
    assert_eq!(decision["space"], json!("copse"));
    decision["decision_id"].as_u64().expect("decision id")
}

/// C154-normal / C154-offer-created / C154-pre-take-snapshot: the owner's own
/// take of Copse, with Grove holding the same 2 wood before the take, is
/// offered in the ordinary Web turn and accepting pays 1 food for 1 point.
#[test]
fn c154_web_owner_buys_the_point_from_a_naturally_equal_pair() {
    let game = c154_natural_pair(0);
    let mut session = session_from_game(game);
    assert!(
        session.view()["decision"].is_null(),
        "no card choice before the owner uses the space"
    );

    session
        .play(&json!({ "space": Space::Copse, "detail": Detail::None }))
        .expect("Copse is a legal human action");
    let decision = session.view()["decision"].clone();
    let id = c154_offer(&decision);
    // The take already emptied Copse; the equal pair came from the pre-take
    // snapshot (post-take would read 0 against Grove's 2).
    assert_eq!(acc(&session.game, Space::Copse), 0);
    assert_eq!(acc(&session.game, Space::Grove), 2);
    let pause_food = session.game.public.players[0].supply.food;
    let pause_wood = session.game.public.players[0].supply.wood;
    assert_eq!(
        pause_wood, 7,
        "1 wood from round 1 and 4 from round 2, + 2 taken"
    );

    // A stale or foreign decision id, or a non-boolean answer, leaves the
    // offer on screen and settles nothing.
    assert!(session
        .resolve_decision(&json!({ "decision_id": id + 1, "confirmed": true }))
        .is_err());
    assert!(session
        .resolve_decision(&json!({ "decision_id": id, "confirmed": "yes" }))
        .is_err());
    assert_eq!(session.view()["decision"], decision);
    assert_eq!(session.game.public.players[0].bonus_points, 0);

    session
        .resolve_decision(&json!({ "decision_id": id, "confirmed": true }))
        .expect("accepting the printed purchase must resolve");
    let owner = &session.game.public.players[0];
    assert_eq!(
        owner.supply.food,
        pause_food - 1,
        "the printed cost is 1 food"
    );
    assert_eq!(owner.bonus_points, 1, "the printed purchase is 1 point");
    assert_eq!(
        owner.supply.wood, pause_wood,
        "the take itself still pays and the purchase costs no wood"
    );
    assert!(
        session.game.pending().is_none(),
        "the offer is answered once"
    );
    // The same take cannot buy a second point.
    assert!(session
        .resolve_decision(&json!({ "decision_id": id, "confirmed": true }))
        .is_err());
    assert_eq!(session.game.public.players[0].bonus_points, 1);
    assert_session_replay(&mut session);
}

/// C154-decline: declining the same offer pays nothing and grants nothing,
/// while the take itself still completes.
#[test]
fn c154_web_owner_decline_pays_nothing() {
    let game = c154_natural_pair(0);
    let mut session = session_from_game(game);
    session
        .play(&json!({ "space": Space::Copse, "detail": Detail::None }))
        .expect("Copse is a legal human action");
    let id = c154_offer(&session.view()["decision"].clone());
    let pause_food = session.game.public.players[0].supply.food;
    let pause_wood = session.game.public.players[0].supply.wood;

    let mut declined = session.clone();
    declined
        .resolve_decision(&json!({ "decision_id": id, "confirmed": false }))
        .expect("declining the printed purchase must resolve");
    let owner = &declined.game.public.players[0];
    assert_eq!(owner.supply.food, pause_food, "declining pays nothing");
    assert_eq!(owner.bonus_points, 0, "declining gains no point");
    assert_eq!(
        owner.supply.wood, pause_wood,
        "the take still pays its 2 wood"
    );
    assert!(declined.game.pending().is_none());
    assert_session_replay(&mut declined);
}

/// C154-zero-food: the equal pair exists, but with no food the printed
/// purchase is unplayable, so the Web turn never pauses for the owner.
///
/// The empty food stock is a fixture: a start player is dealt two food, and
/// the point of this case is the unaffordable branch (mirrored from the
/// effect-level C154-zero-food contract), not how the stock got there.
#[test]
fn c154_web_zero_food_never_offers() {
    let mut game = c154_natural_pair(0);
    game.public.players[0].supply.food = 0;
    let mut session = session_from_game(game);
    session
        .play(&json!({ "space": Space::Copse, "detail": Detail::None }))
        .expect("Copse is a legal human action");
    assert!(
        session.view()["decision"].is_null(),
        "an unaffordable offer must not be presented"
    );
    assert!(session.game.pending().is_none());
    let owner = &session.game.public.players[0];
    assert_eq!(owner.supply.food, 0);
    assert_eq!(owner.bonus_points, 0);
    assert_eq!(owner.supply.wood, 7, "the take itself still pays");
}

/// C154-other-player: the card fires only on the owner's own use. With C154
/// played by seat 1, the human's take of the same equal pair offers nothing.
#[test]
fn c154_web_non_owner_use_offers_nothing() {
    let game = c154_natural_pair(1);
    assert!(
        game.public.players[1]
            .played_cards
            .iter()
            .any(|id| id == "C154"),
        "seat 1 owns C154"
    );
    let mut session = session_from_game(game);
    session
        .play(&json!({ "space": Space::Copse, "detail": Detail::None }))
        .expect("Copse is a legal human action");
    assert!(
        session.view()["decision"].is_null(),
        "another owner's card must not ask the human"
    );
    assert!(session.game.pending().is_none());
    assert_eq!(
        session.game.public.players[0].supply.wood, 7,
        "the take itself still pays"
    );
    assert_eq!(session.game.public.players[0].bonus_points, 0);
}

/// The live offer survives save -> reload and settles to the same state as the
/// live session (save, re-load, answer, replay).
#[test]
fn c154_web_offer_survives_save_and_reload() {
    let game = c154_natural_pair(0);
    let mut session = session_from_game(game);
    session
        .play(&json!({ "space": Space::Copse, "detail": Detail::None }))
        .expect("Copse is a legal human action");
    let decision = session.view()["decision"].clone();
    let id = c154_offer(&decision);

    let save = session
        .export_save()
        .expect("the live offer must be savable");
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&save).expect("the save must load");
    assert_eq!(
        restored.view()["decision"],
        decision,
        "the reloaded session must show the same offer"
    );
    assert_eq!(restored.game.state_hash(), session.game.state_hash());

    restored
        .resolve_decision(&json!({ "decision_id": id, "confirmed": true }))
        .expect("accepting on the reloaded session must resolve");
    session
        .resolve_decision(&json!({ "decision_id": id, "confirmed": true }))
        .expect("accepting on the live session must resolve");
    assert_eq!(
        restored.game.public, session.game.public,
        "accepting after a reload must reach the same state as the live turn"
    );
    assert_eq!(restored.game.state_hash(), session.game.state_hash());
    assert_eq!(restored.game.public.players[0].bonus_points, 1);
    assert_session_replay(&mut restored);
}

#[test]
fn c154_web_final_harvest_placement_preserves_choice_and_replays() {
    let mut game = c154_natural_pair(0);
    // Seat 1 takes Meeting Place, and then empties Forest. Leaving Copse
    // untouched at 2 in round 3 means both Wood piles contain 3 at R4.
    // No resource or turn injection is used.
    for (seat, space) in [
        Space::DayLaborer,
        Space::MeetingPlace,
        Space::ClayPit,
        Space::Fishing,
    ]
    .into_iter()
    .enumerate()
    {
        use_space(&mut game, seat, space);
    }
    for (seat, space) in [
        Space::GrainSeeds,
        Space::Forest,
        Space::ReedBank,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .enumerate()
    {
        use_space(&mut game, seat, space);
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.start_player, 1);
    assert_eq!(acc(&game, Space::Copse), 3);
    assert_eq!(acc(&game, Space::Forest), 3);
    for (seat, space) in [
        (1, Space::ClayPit),
        (2, Space::ReedBank),
        (3, Space::Fishing),
        (0, Space::DayLaborer),
        (1, Space::GrainSeeds),
        (2, Space::TravelingPlayers),
        (3, Space::Hollow),
    ] {
        use_space(&mut game, seat, space);
    }
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.workers_placed, vec![1, 2, 2, 2]);
    assert!(game.will_harvest_after_work());
    let food = game.public.players[0].supply.food;
    let wood = game.public.players[0].supply.wood;
    let points = game.public.players[0].bonus_points;
    assert!(food >= 5);

    let mut session = session_from_game(game);
    session
        .play(&json!({"space": Space::Copse, "detail": Detail::None}))
        .unwrap();
    let decision = session.view()["decision"].clone();
    let id = c154_offer(&decision);
    for confirmed in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id": id, "confirmed": confirmed}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("C154's final work choice must resume into ordinary feeding");
        };
        let trial = work.final_work_projection(&branch.game).unwrap();
        assert_eq!(trial.public.workers_placed, vec![2, 2, 2, 2]);
        assert_eq!(trial.public.players[0].supply.wood, wood + 3);
        assert_eq!(
            trial.public.players[0].supply.food,
            food - u32::from(confirmed)
        );
        assert_eq!(
            trial.public.players[0].bonus_points,
            points + i32::from(confirmed)
        );
        let preview = work.preview(&branch.game, None).unwrap();
        assert_eq!(branch.view()["harvest"]["preview"], json!(preview));
        assert_eq!(preview.players[0].supply.wood, wood + 3);
        assert_eq!(
            preview.players[0].supply.food,
            food - u32::from(confirmed)
        );
        branch
            .harvest(&json!({"feeding": FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("ordinary feeding must lead to breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding": BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            branch.game.public.players[0].supply.food,
            food - u32::from(confirmed) - 4
        );
        assert_eq!(branch.game.public.players[0].supply.wood, wood + 3);
        assert_eq!(
            branch.game.public.players[0].bonus_points,
            points + i32::from(confirmed)
        );
        assert_session_replay(&mut branch);
    }
}
