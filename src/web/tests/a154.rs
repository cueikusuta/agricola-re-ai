//! A154 主計官 (Paymaster) canonical Web verification on a controlled 4-player
//! supplemental test deal. The normal implemented pool still excludes A154
//! (`has_unwired_gameplay_effect` hold is untouched); these tests add exactly
//! the registered A154 definition to the test CardSet and deal it legally
//! through `Game::with_cards_and_hands_with_start_player`, then drive the real
//! Web `Session` view/answer/resume/replay paths.

use super::replay::assert_session_replay;
use super::*;
use crate::cards::{card_definition, card_set_for_game, CardKind};
use crate::harvest::FeedSource;

fn a154_web_game(owner_seat: usize) -> Game {
    a154_web_game_with_start(owner_seat, 0)
}

/// Same controlled supplemental deal with an explicit start player, so a
/// test can place a chosen seat last within every round.
fn a154_web_game_with_start(owner_seat: usize, start_player: usize) -> Game {
    a154_web_game_deal(owner_seat, start_player, None)
}

/// Same deal with A159 also dealt into a chosen seat's hand (instead of
/// resting in the undealt pool), so a test can play it at Lessons through
/// the engine. Out-of-band `played_cards` installs break the save's replay
/// verification (the reconstructed prestate differs from the mutated
/// state), so tests that end in `assert_session_replay` must move cards
/// only through logged placements.
fn a154_web_game_deal(owner_seat: usize, start_player: usize, a159_owner: Option<usize>) -> Game {
    let mut set = card_set_for_game(4, true);
    // The pool hold remains in force; only this test deal adds A154.
    assert!(
        set.definition("A154").is_none(),
        "A154 stays out of the normal 4-player deal pool"
    );
    set.definitions.push(card_definition("A154").unwrap());

    let mut hands = vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    hands[owner_seat].push("A154".to_owned());
    if let Some(seat) = a159_owner {
        hands[seat].push("A159".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && card.id != "A154" && a159_owner.is_none_or(|_| card.id != "A159")
        });
        for hand in hands.iter_mut() {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|def| def.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 154,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        start_player,
    )
    .unwrap()
}

/// Spaces a filler placement must not take: A154's food spaces (no unintended
/// offer), Lessons (needs a card choice), Grain Seeds (keeps the owner's grain
/// exact) and Meeting Place (the starting-player space, which would reorder
/// the seats).
const FILLER_AVOID: &[Space] = &[
    Space::Fishing,
    Space::TravelingPlayers,
    Space::Lessons,
    Space::ExtraLessons,
    Space::GrainSeeds,
    Space::MeetingPlace,
];

/// Plays one filler placement for the active seat: the first legal space that
/// is not in `avoid` and that the engine accepts. Used only to advance past
/// placements a test does not assert on.
fn fill_one(game: &mut Game, avoid: &[Space]) {
    for space in game.legal_spaces() {
        if avoid.contains(&space) {
            continue;
        }
        let mut trial = game.clone();
        if trial
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .is_ok()
        {
            *game = trial;
            return;
        }
    }
    panic!("no filler placement for seat {}", game.public.active_player);
}

/// Filler spaces that trigger none of the played interrupt cards (A154:
/// Fishing / Traveling Players, A159: Fishing / Reed Bank, A156: Reed Bank /
/// Quarries / animal markets) and that commit with a deterministic detail:
/// pure accumulation spaces use `Detail::None`, and Farmland uses a
/// deterministic first-legal-cell `Detail::Plow` (its plain `Detail::None`
/// apply always fails with "plow details required"). With both seat-0
/// workers on controlled spaces (Day Laborer, then Traveling Players as an
/// owner self-use), the rounds before the round-4 harvest need at most six
/// filler placements against these eight candidates. Grain Seeds can
/// trigger only the unplayed E095 Miller. Meeting Place is excluded because
/// it would reorder the seats, and Day Laborer and Traveling Players
/// because the seat-0 branches reserve them.
const NON_TRIGGER_FILLERS: &[Space] = &[
    Space::Forest,
    Space::ClayPit,
    Space::Hollow,
    Space::ResourceMarket,
    Space::Copse,
    Space::Grove,
    Space::Farmland,
    Space::GrainSeeds,
];

/// First farm cell that a plain Farmland placement may plow for `seat`,
/// probed with the same engine legality rule the web layer uses for plow
/// offers (empty, unstabled cell adjacent to an existing field once any
/// exists, C037 food cost and future-site locks included).
fn first_legal_plow_cell(game: &Game, seat: usize) -> Option<usize> {
    let player = &game.public.players[seat];
    (0..crate::model::FARM_CELLS)
        .find(|&cell| crate::engine::plow_at(&mut player.clone(), cell, true).is_ok())
}

/// Deterministic placement detail for a filler space: Farmland needs an
/// explicit plow cell, every other entry commits with `Detail::None`.
fn filler_detail(game: &Game, space: &Space) -> Option<Detail> {
    match space {
        Space::Farmland => {
            let seat = game.public.active_player;
            first_legal_plow_cell(game, seat).map(|cell| Detail::Plow { cell })
        }
        _ => Some(Detail::None),
    }
}

/// Plays one filler placement for the active seat from `spaces`: the first
/// listed legal space whose deterministic detail apply commits without
/// opening any decision. Callers pass only spaces that trigger none of the
/// played interrupt cards, so the loop can neither open an unresolvable
/// offer nor starve behind one. The starvation panic enumerates every
/// candidate's rejection reason (legality, plow-cell probe, apply error or
/// opened decision) plus the round and the used set, so one CI failure
/// alone pinpoints the anomaly.
fn fill_one_from(game: &mut Game, spaces: &[Space]) {
    let legal = game.legal_spaces();
    let mut reasons: Vec<String> = Vec::new();
    for space in spaces {
        if !legal.contains(space) {
            reasons.push(format!("{space:?}:illegal"));
            continue;
        }
        let Some(detail) = filler_detail(game, space) else {
            reasons.push(format!("{space:?}:no-legal-plow-cell"));
            continue;
        };
        let mut trial = game.clone();
        match trial.apply(Action {
            space: *space,
            detail,
        }) {
            Err(err) => reasons.push(format!("{space:?}:apply-err:{err}")),
            Ok(()) if trial.pending().is_some() => reasons.push(format!("{space:?}:pending")),
            Ok(()) => {
                *game = trial;
                return;
            }
        }
    }
    panic!(
        "no filler from the safe list for seat {} (round {}, used {:?}): {}",
        game.public.active_player,
        game.public.round,
        game.public.used,
        reasons.join(", ")
    );
}

/// Round 1: owner gains 1 grain at Grain Seeds; round 2: owner plays A154 at
/// Lessons, leaving seat 1 as the active player for a rival space use.
fn a154_ready(game: &mut Game, owner_seat: usize) {
    match owner_seat {
        0 => {
            a129_use_space(game, 0, Space::GrainSeeds, Detail::None);
            a129_use_space(game, 1, Space::DayLaborer, Detail::None);
            a129_use_space(game, 2, Space::Forest, Detail::None);
            a129_use_space(game, 3, Space::ClayPit, Detail::None);
            a129_use_space(
                game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A154".into(),
                },
            );
        }
        1 => {
            a129_use_space(game, 0, Space::DayLaborer, Detail::None);
            a129_use_space(game, 1, Space::GrainSeeds, Detail::None);
            a129_use_space(game, 2, Space::Forest, Detail::None);
            a129_use_space(game, 3, Space::ClayPit, Detail::None);
            a129_use_space(game, 0, Space::ReedBank, Detail::None);
            a129_use_space(
                game,
                1,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A154".into(),
                },
            );
        }
        other => panic!("unsupported owner seat {other}"),
    }
    assert!(game.public.players[owner_seat]
        .played_cards
        .iter()
        .any(|id| id == "A154"));
}

#[test]
fn a154_web_four_player_fishing_accept_decline_rejections_and_replay() {
    let mut game = a154_web_game(0);
    a154_ready(&mut game, 0);
    assert_eq!(game.public.active_player, 1);
    let owner_grain_before = game.public.players[0].supply.get(Good::Grain);
    let actor_grain_before = game.public.players[1].supply.get(Good::Grain);
    let actor_food_before = game.public.players[1].supply.get(Good::Food);
    let fishing_reward = game
        .public
        .accumulations
        .get(&Space::Fishing)
        .copied()
        .unwrap_or(0);
    assert!(owner_grain_before >= 1 && fishing_reward >= 1);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None,
    }));
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "a154_paymaster");
    assert_eq!(decision["source_card"], "A154");
    assert_eq!(decision["player"], 0);
    assert_eq!(decision["actor"], 1);
    assert_eq!(decision["space"], json!(Space::Fishing));
    assert_eq!(decision["grain"], 1);
    assert_eq!(decision["points"], 1);
    let id = decision["decision_id"].as_u64().unwrap();
    assert_eq!(session.game.pending().unwrap().player, 0);

    let saved = session.export_save().unwrap();
    let mut restored = Session::new(session.game.config.clone()).unwrap();
    restored.import_save(&saved).unwrap();
    assert_eq!(restored.view()["decision"], decision);

    // Wrong decision id, extra field, non-boolean value and cancel are rejected
    // without touching the saved state.
    for bad in [
        json!({"decision_id": id + 1, "accept": true}),
        json!({"decision_id": id, "accept": true, "actor": 2}),
        json!({"decision_id": id, "accept": "true"}),
        json!({"decision_id": id, "cancel": true}),
    ] {
        assert!(restored.resolve_decision(&bad).is_err(), "reject {bad}");
        assert_eq!(restored.export_save().unwrap(), saved);
    }

    for accept in [false, true] {
        let mut branch = restored.clone();
        branch
            .resolve_decision(&json!({"decision_id": id, "accept": accept}))
            .unwrap();
        let players = &branch.game.public.players;
        assert_eq!(
            players[0].supply.get(Good::Grain),
            owner_grain_before - u32::from(accept),
            "owner pays exactly 1 grain only on accept"
        );
        assert_eq!(
            players[1].supply.get(Good::Grain),
            actor_grain_before + u32::from(accept),
            "acting player receives the grain"
        );
        assert_eq!(
            players[0].bonus_points,
            i32::from(accept),
            "owner scores 1 bonus point only on accept"
        );
        assert_eq!(
            players[1].supply.get(Good::Food),
            actor_food_before + fishing_reward,
            "the Fishing space reward is collected independently of the gift"
        );
        assert_ne!(branch.game.public.active_player, 1, "the turn advances");
        assert!(!branch.game.public.finished);
        assert_session_replay(&mut branch);
    }
}

#[test]
fn a154_web_traveling_players_and_consecutive_uses() {
    let mut game = a154_web_game(0);
    // Round 1: the owner takes Grain Seeds; the other round-1 placements are
    // fillers, so the round ends and round 2 opens with seat 0.
    a129_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 2, Space::Forest, Detail::None);
    a129_use_space(&mut game, 3, Space::ClayPit, Detail::None);
    while game.public.round == 1 {
        fill_one(&mut game, FILLER_AVOID);
    }
    // Round 2: the owner's second Grain Seeds (2 grain before A154), three
    // fillers, then A154 at Lessons.
    a129_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
    for _ in 0..3 {
        fill_one(&mut game, FILLER_AVOID);
    }
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A154".into(),
        },
    );
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 2);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let traveling_reward = session
        .game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .copied()
        .unwrap_or(0);
    let actor1_food = session.game.public.players[1].supply.get(Good::Food);
    assert!(session.try_cpu_candidate(&Action {
        space: Space::TravelingPlayers,
        detail: Detail::None,
    }));
    let first = session.view()["decision"].clone();
    assert_eq!(first["type"], "a154_paymaster");
    assert_eq!(first["space"], json!(Space::TravelingPlayers));
    assert_eq!(first["actor"], 1);
    let first_id = first["decision_id"].as_u64().unwrap();
    assert_eq!(first_id, session.game.pending().unwrap().id);
    // Settle only the decision first so the remaining canonical placements can
    // be driven explicitly instead of being consumed by advance_cpu().
    let mut game = session.game.clone();
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"accept": true}),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[1].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[0].bonus_points, 1);
    assert_eq!(
        game.public.players[1].supply.get(Good::Food),
        actor1_food + traveling_reward,
        "Traveling Players food reward is independent of the A154 grain gift"
    );
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert_session_replay(&mut session);

    // Seat 1 has placed its second worker. Fill up to seat 2's turn while
    // keeping the food spaces free for the second offer.
    let mut game = session.game.clone();
    while game.public.active_player != 2 {
        fill_one(&mut game, FILLER_AVOID);
    }
    assert_eq!(game.public.active_player, 2);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None,
    }));
    let second = session.view()["decision"].clone();
    assert_eq!(second["type"], "a154_paymaster");
    assert_eq!(second["actor"], 2);
    let second_id = second["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id": second_id, "accept": true}))
        .unwrap();
    assert_eq!(session.game.public.players[0].supply.get(Good::Grain), 0);
    assert_eq!(session.game.public.players[2].supply.get(Good::Grain), 1);
    assert_eq!(session.game.public.players[0].bonus_points, 2);
    assert_session_replay(&mut session);
}

#[test]
fn a154_web_negative_scopes_empty_supply_self_use_and_cpu_default() {
    // Empty owner supply: no offer when a rival uses Fishing.
    let mut game = a154_web_game(0);
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 1, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 2, Space::Forest, Detail::None);
    a129_use_space(&mut game, 3, Space::ClayPit, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A154".into(),
        },
    );
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None,
    }));
    assert!(
        session.view()["decision"].is_null(),
        "no A154 decision without 1 grain"
    );
    assert_eq!(session.game.public.players[0].bonus_points, 0);

    // Owner self-use and non-food-accumulation rival spaces never open a
    // decision, even with grain in supply.
    let mut game = a154_web_game(0);
    a154_ready(&mut game, 0);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.game.public.players[0].supply.get(Good::Grain) >= 1);
    let owner_grain = session.game.public.players[0].supply.get(Good::Grain);
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ReedBank,
        detail: Detail::None,
    }));
    assert!(
        session.view()["decision"].is_null(),
        "Reed Bank is not a food accumulation space"
    );
    // Finish the round with fillers that leave Fishing free, so seat 0 (the
    // A154 owner) uses Fishing themselves.
    let mut game = session.game.clone();
    while game.public.active_player != 0 {
        fill_one(&mut game, FILLER_AVOID);
    }
    a129_use_space(&mut game, 0, Space::Fishing, Detail::None);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(game.public.players[0].supply.get(Good::Grain), owner_grain);
    assert!(!game.has_pending(), "self-use never opens an A154 offer");

    // CPU owner (seat 1) defaults to declining: the human actor's move never
    // spends the CPU owner's grain without an explicit owner decision.
    let mut game = a154_web_game(1);
    a154_ready(&mut game, 1);
    assert_eq!(game.public.active_player, 2);
    // Seats 2 and 3 place their second workers as fillers, ending round 1.
    fill_one(&mut game, FILLER_AVOID);
    fill_one(&mut game, FILLER_AVOID);
    assert_eq!(game.public.active_player, 0);
    let cpu_grain = game.public.players[1].supply.get(Good::Grain);
    assert!(cpu_grain >= 1);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space": Space::Fishing, "detail": Detail::None}))
        .unwrap();
    assert_eq!(
        session.game.public.players[1].supply.get(Good::Grain),
        cpu_grain
    );
    assert_eq!(session.game.public.players[1].bonus_points, 0);
    assert!(session.view()["decision"].is_null());
    assert_session_replay(&mut session);
}

#[test]
fn a154_web_final_work_before_manual_harvest() {
    let mut game = a154_web_game(0);
    // Round 1-3 setup; round 4's last (seat 3) placement is Fishing, followed
    // by a manual harvest. Owner keeps 1 grain and 2 food for feeding.
    a129_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 2, Space::Forest, Detail::None);
    a129_use_space(&mut game, 3, Space::ClayPit, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A154".into(),
        },
    );
    // Fill the rest through the engine. The owner takes Day Laborer for food
    // when it is free; the loop stops at seat 3's last placement of round 4,
    // the placement that triggers the manual harvest. Fishing stays free for it.
    while !(game.public.round == 4 && game.will_harvest_after_work()) {
        if game.public.active_player == 0 && game.legal_spaces().contains(&Space::DayLaborer) {
            a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
        } else {
            fill_one(&mut game, FILLER_AVOID);
        }
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 3);
    assert!(game.will_harvest_after_work());
    let owner_grain = game.public.players[0].supply.get(Good::Grain);
    let actor_grain = game.public.players[3].supply.get(Good::Grain);
    assert!(owner_grain >= 1);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None,
    }));
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "a154_paymaster");
    assert_eq!(decision["actor"], 3);
    let id = decision["decision_id"].as_u64().unwrap();
    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id": id, "accept": accept}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("manual feeding expected after the final-work A154 decision");
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.get(Good::Grain),
            owner_grain - u32::from(accept)
        );
        assert_eq!(
            projected.players[3].supply.get(Good::Grain),
            actor_grain + u32::from(accept)
        );
        assert_eq!(
            projected.players[0].bonus_points,
            i32::from(accept),
            "bonus point is committed before the harvest preview"
        );
        // FeedingPlan::validate requires every feed source exactly once, so
        // the owner's stored-food-then-grain intent is expressed as the head
        // of a full nine-source plan (canonical FeedSource::ALL order).
        branch
            .harvest(&json!({"feeding":FeedingPlan {
                priorities: vec![
                    FeedSource::StoredFood,
                    FeedSource::Grain,
                    FeedSource::Joinery,
                    FeedSource::Pottery,
                    FeedSource::Basketry,
                    FeedSource::Vegetables,
                    FeedSource::Sheep,
                    FeedSource::Boar,
                    FeedSource::Cattle,
                ],
                preserve_pairs_first: false,
                ..FeedingPlan::default()
            }}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding expected after feeding");
        };
        let projected = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&projected.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.round, 5);
        assert_eq!(
            branch.game.public.players[0].bonus_points,
            i32::from(accept)
        );
        assert_session_replay(&mut branch);
    }
}

#[test]
fn a154_web_fishing_a159_then_a154_chained_decisions() {
    // Shared-tail regression through the real Web Session path: seat 0 owns
    // both A159 and A154, seat 1 uses Fishing. Accepting (or declining) the
    // A159 offer must surface the A154 offer as the next decision instead of
    // completing the turn. Controlled install on the supplemental test deal,
    // like the single-offer tests above; the pool hold is untouched.
    let mut game = a154_web_game(0);
    game.public.players[0].played_cards = vec!["A159".to_string(), "A154".to_string()];
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.grain = 1;
    let pile = game
        .public
        .accumulations
        .get(&Space::Fishing)
        .copied()
        .unwrap_or(0);

    // Seat 0 fills before the Session exists (so its turn is already spent);
    // seat 1's Fishing placement then goes through the Session staging path
    // via try_cpu_candidate, which stages the A159 offer as a
    // PostWorkSequence decision. (Session::play would advance_cpu through
    // seats 1-3 immediately.)
    a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.active_player, 1);
    // Snapshot after seat 0's filler (DayLaborer pays 2 food to seat 0).
    let owner_before = game.public.players[0].supply.clone();
    let actor_before = game.public.players[1].supply.clone();

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None,
    }));

    let first = session.view()["decision"].clone();
    assert_eq!(first["type"], "a159_joiner_of_the_sea", "{first}");
    assert_eq!(
        first["actor"], 1,
        "the Fishing actor is offered to seat 0: {first}"
    );
    let first_id = first["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id": first_id, "accept": true}))
        .unwrap();

    let second = session.view()["decision"].clone();
    assert_eq!(
        second["type"], "a154_paymaster",
        "A154 must open after A159 through the Web path: {second}"
    );
    assert_eq!(second["player"], 0);
    let second_id = second["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id": second_id, "accept": true}))
        .unwrap();

    let players = &session.game.public.players;
    assert_eq!(players[0].supply.get(Good::Wood), owner_before.wood - 1);
    assert_eq!(
        players[0].supply.get(Good::Food),
        owner_before.food + 2,
        "A159 Fishing food applied exactly once"
    );
    assert_eq!(players[0].supply.get(Good::Grain), owner_before.grain - 1);
    assert_eq!(players[0].bonus_points, 1, "A154 bonus point applied once");
    assert_eq!(players[1].supply.get(Good::Wood), actor_before.wood + 1);
    assert_eq!(players[1].supply.get(Good::Grain), actor_before.grain + 1);
    assert_eq!(
        players[1].supply.get(Good::Food),
        actor_before.food + pile,
        "the Fishing pile is collected exactly once"
    );
    // No workers_placed assert here: resolving the second offer advances
    // the CPU seats and may roll into round 2 (resetting the per-round
    // counters); the engine-path tests assert the +1 placement count.
}

#[test]
fn a159_a156_web_reedbank_cpu_after_human_a159() {
    // Shared-tail P1 (mixed owners) through the real Web Session path:
    // seat 0 (human) owns A159, seat 2 (CPU) owns A156, and seat 1's Reed
    // Bank use is the final worker of round 4 (the round starts from seat 2,
    // so seat 1 places last). The human's A159 answer must be presented, and
    // the session must not strand on a decision nobody can answer. The
    // staged sequence can only pause on the human seat's offer (it has no
    // CPU default for the Buyer decision), so the fixture keeps seat 2's
    // food at zero and the A156 offer never opens here; the accept-only
    // Buyer decline behavior is covered by the engine-path tests. Rolling
    // the round into the manual harvest keeps every session step
    // deterministic: no session-CPU placement has to be predicted.
    let mut game = a154_web_game_with_start(0, 2);
    // Direct installs like the chained-decisions test above (A159/A156
    // are not Lessons-playable in round 1) on the proven seed-154 deal.
    assert!(game.card_set.definition("A156").is_some());
    assert!(game.card_set.definition("A159").is_some());
    // A direct install must MOVE the card out of its dealt zone: the same id
    // in a played area and in hands/undealt breaks the engine's card
    // partition invariant, and every round-boundary apply then fails with
    // "card missing, duplicate or unknown" (CI run 53190009449: the last
    // filler placement of each round can never commit and the loop starves).
    // Remove the dealt copies first, then install the owners.
    for id in ["A159", "A156"] {
        game.cards.undealt.retain(|card| card != id);
        for hand in &mut game.cards.hands {
            hand.retain(|card| card != id);
        }
    }
    game.public.players[0].played_cards = vec!["A159".to_string()];
    game.public.players[2].played_cards = vec!["A156".to_string()];
    while !(game.public.round == 4 && game.will_harvest_after_work()) {
        if game.public.active_player == 0 {
            // Same controlled seat-0 spend as the failing test above: Day
            // Laborer, then a Traveling Players owner self-use, keeping six
            // filler placements per round against eight candidates.
            if game.legal_spaces().contains(&Space::DayLaborer) {
                a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
            } else if game.legal_spaces().contains(&Space::TravelingPlayers) {
                a129_use_space(&mut game, 0, Space::TravelingPlayers, Detail::None);
            } else {
                fill_one_from(&mut game, NON_TRIGGER_FILLERS);
            }
        } else {
            fill_one_from(&mut game, NON_TRIGGER_FILLERS);
        }
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 1);
    assert!(game.will_harvest_after_work());
    // The A159 offer opens on the owner's wood; seat 2's food stays at zero
    // so the Buyer offer (which requires one food) cannot open inside the
    // staged sequence, which has no CPU answer for it.
    game.public.players[0].supply.wood = 1;
    game.public.players[2].supply.food = 0;
    let owner_before = game.public.players[0].supply.clone();
    let actor_before = game.public.players[1].supply.clone();
    let a156_before = game.public.players[2].supply.clone();

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ReedBank,
        detail: Detail::None,
    }));

    let first = session.view()["decision"].clone();
    assert_eq!(first["type"], "a159_joiner_of_the_sea", "{first}");
    assert_eq!(
        first["actor"], 1,
        "the Reed Bank actor is offered to seat 0"
    );
    let first_id = first["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id": first_id, "accept": true}))
        .unwrap();

    assert!(
        session.game.pending().is_none(),
        "no unanswerable Buyer offer may strand the staged sequence"
    );
    // The final-worker placement rolls the round into the manual harvest.
    assert!(
        matches!(&session.pending, Some(PendingHarvest::Feeding(_))),
        "manual feeding expected after the final-worker Reed Bank tail"
    );
    // The accept's resource effects live in the queued harvest work (the
    // staged sequence replays when the harvest resolves), so resolve the
    // manual harvest and assert the durable effects on the committed state:
    // the accepted A159 handed the owner's wood to the Reed Bank actor and
    // paid the owner 3 Reed Bank food, which the size-2 family then ate
    // from 18 down to 14 (owner_before.food = 15: the deal's 3 plus four
    // Day Laborer uses at +2 and four Traveling Players uses at +1).
    session
        .harvest(&json!({"feeding": FeedingPlan {
            preserve_pairs_first: false,
            ..FeedingPlan::default()
        }}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding expected after feeding");
    };
    let projected = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding": BreedingPlan::simple(&projected.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    let players = &session.game.public.players;
    assert_eq!(
        players[0].supply.get(Good::Wood),
        owner_before.wood - 1,
        "the accepted A159 paid the owner's wood exactly once"
    );
    assert_eq!(
        players[1].supply.get(Good::Wood),
        actor_before.wood + 1,
        "the Reed Bank actor received the handed wood"
    );
    assert_eq!(
        players[0].supply.get(Good::Food),
        owner_before.food + 3 - 4,
        "A159 Reed Bank food (3) applied once; the size-2 family ate 4"
    );
    assert!(
        players[2].played_cards.iter().any(|card| card == "A156"),
        "seat 2 keeps the played A156 occupation"
    );
    // Seat 2's reed is not frozen at the snapshot value, but A156 did not
    // move it either. The breeding resolution rolls the round to 5 with the
    // start-player marker still on seat 2 (start_round keeps start_player),
    // so the post-breeding advance_cpu places seat 2 first. The evaluation
    // policy scores FarmExpansion with the board's highest prior, 70, for
    // seat 2 (reed 4 >= 2, wood 12 >= 5 from the four Forest fillers, family
    // 2 == rooms 2), and its detail plan builds exactly one room
    // (can_build_room_with_reed_discount + empty_room_target) at the ordinary
    // charge of 5 wood + 2 reed (room_build_cost_for_round wood house = 5;
    // effective_room_reed_cost_for_round default = 2; no C128, no cost
    // waiver). The committed state therefore carries a156_before.reed - 2.
    // The A156 check stays strict: a wrongly opened Buyer offer would add
    // the common-stock reed on top of that charge (its 1-food gift is
    // impossible at the fixture's zero food, which is why the dispatch gate
    // closed the offer), landing on 3 reed here instead.
    assert_eq!(
        players[2].supply.get(Good::Reed),
        a156_before.reed - 2,
        "round-5 CPU built one room (5 wood + 2 reed); A156 still added no reed"
    );
}

#[test]
fn a154_web_final_worker_cpu_a159_prefix_then_human_a154() {
    // Shared-tail P1 (CPU prefix before harvest): seat 2 (CPU) owns A159,
    // seat 0 (human) owns A154, and seat 3's Fishing use is the final worker
    // of the round. The staging must record the CPU A159 decline and still
    // present the human's A154 decision before the manual harvest, instead
    // of dropping it into the ordinary harvest queue.
    let mut game = a154_web_game_deal(0, 0, Some(2));
    // Same proven opening as `a154_web_final_work_before_manual_harvest`
    // (A154 played at Lessons in round 2), with A159 dealt straight into
    // seat 2's hand and played at Lessons in round 2 below. Out-of-band
    // state edits (played_cards installs, supply writes) are avoided
    // entirely: this test ends in `assert_session_replay`, whose save
    // import replays the event log from the dealt prestate and rejects any
    // unlogged divergence with "replay prestate hash mismatch". Fillers
    // take only spaces that trigger none of the played interrupt cards
    // (A154: Fishing/Traveling Players, A159: Fishing/Reed Bank), so Reed
    // Bank, Fishing and Traveling Players stay untouched and the loop
    // cannot starve behind a human-owned offer a filler must not answer.
    a129_use_space(&mut game, 0, Space::GrainSeeds, Detail::None);
    a129_use_space(&mut game, 1, Space::DayLaborer, Detail::None);
    a129_use_space(&mut game, 2, Space::Forest, Detail::None);
    a129_use_space(&mut game, 3, Space::ClayPit, Detail::None);
    a129_use_space(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A154".into(),
        },
    );

    while !(game.public.round == 4 && game.will_harvest_after_work()) {
        if game.public.active_player == 0 {
            // Seat 0 spends both workers on controlled spaces: Day Laborer
            // for harvest food, then Traveling Players as an owner self-use.
            // The A154/A159/A156 offer scans walk owners from offset 1 after
            // the actor, so an owner's own placement never opens their own
            // offer, and TP triggers neither A159 (Fishing/Reed Bank) nor
            // A156 (Reed Bank/quarries/markets). Filler demand drops to six
            // per round against eight committable candidates (Farmland
            // plows): two spare instead of the old zero margin.
            if game.legal_spaces().contains(&Space::DayLaborer) {
                a129_use_space(&mut game, 0, Space::DayLaborer, Detail::None);
            } else if game.legal_spaces().contains(&Space::TravelingPlayers) {
                a129_use_space(&mut game, 0, Space::TravelingPlayers, Detail::None);
            } else {
                fill_one_from(&mut game, NON_TRIGGER_FILLERS);
            }
        } else if game.public.active_player == 2
            && !game.public.players[2]
                .played_cards
                .contains(&"A159".to_string())
            && game.legal_spaces().contains(&Space::Lessons)
        {
            // Round 2's first seat-2 turn plays the dealt A159 at Lessons:
            // A159 costs nothing and is an ordinary occupation, the engine
            // moves it hand -> played (logged, replay-consistent, and the
            // card partition stays valid), and the owner-scan of every
            // offer excludes the actor, so seat 2's own play opens nothing.
            a129_use_space(
                &mut game,
                2,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A159".into(),
                },
            );
        } else {
            fill_one_from(&mut game, NON_TRIGGER_FILLERS);
        }
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 3);
    assert!(game.will_harvest_after_work());
    // The CPU A159 prefix must actually open (owner holds wood) and the
    // human A154 must be affordable (owner holds grain): the loop's fills
    // gave seat 2 two Copse placements (wood) and the round-1 Grain Seeds
    // setup gave seat 0 one grain, all through logged placements. Snapshot
    // seat 2's supply before staging so the decline assert reads "wood
    // kept" without an out-of-band supply write (which the save's replay
    // verification would reject).
    let a159_owner_before = game.public.players[2].supply.clone();

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None,
    }));

    let decision = session.view()["decision"].clone();
    assert_eq!(
        decision["type"], "a154_paymaster",
        "the human A154 must open after the CPU A159 prefix: {decision}"
    );
    assert_eq!(decision["player"], 0);
    assert_eq!(decision["actor"], 3);
    let id = decision["decision_id"].as_u64().unwrap();
    session
        .resolve_decision(&json!({"decision_id": id, "accept": true}))
        .unwrap();

    let Some(PendingHarvest::Feeding(work)) = &session.pending else {
        panic!("manual feeding expected after the final-worker A154 decision");
    };
    let projected = work.preview(&session.game, None).unwrap();
    assert_eq!(projected.players[0].supply.get(Good::Grain), 0);
    assert_eq!(
        projected.players[0].bonus_points, 1,
        "A154 bonus point is committed before the harvest preview"
    );
    assert_eq!(
        session.game.public.players[2].supply.get(Good::Wood),
        a159_owner_before.wood,
        "the CPU A159 prefix was declined exactly once (wood kept)"
    );
    session
        .harvest(&json!({"feeding": FeedingPlan {
            preserve_pairs_first: false,
            ..FeedingPlan::default()
        }}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding expected after feeding");
    };
    let projected = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding": BreedingPlan::simple(&projected.players[0])}))
        .unwrap();
    assert_eq!(session.game.public.round, 5);
    assert_eq!(session.game.public.players[0].bonus_points, 1);
    assert_session_replay(&mut session);
}
