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
    let mut set = card_set_for_game(4, true);
    // The pool hold remains in force; only this test deal adds A154.
    assert!(
        set.definition("A154").is_none(),
        "A154 stays out of the normal 4-player deal pool"
    );
    set.definitions.push(card_definition("A154").unwrap());

    let mut hands = vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    hands[owner_seat].push("A154".to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A154");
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

// A legal controlled deal, with both required owners receiving their actual
// registered cards in hand. The remainder of the hands are normal definitions.
// No stock, played-area, pending or event-history writes are used.
fn optional_tail_legal_deal(assign: &[(usize, &str)], start: usize) -> Game {
    let mut set = card_set_for_game(4, true);
    assert!(set.definition("A154").is_none());
    for &(_, id) in assign {
        if set.definition(id).is_none() {
            set.definitions.push(card_definition(id).unwrap());
        }
    }
    let mut hands = vec![Vec::new(); 4];
    for &(seat, id) in assign {
        hands[seat].push(id.to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !assign.iter().any(|(_, id)| *id == card.id.as_str())
        });
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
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
        start,
    )
    .unwrap()
}

// Advance only ordinary legal placements, reserving the final trigger and
// start-player space. Required occupations are played from actual hands and
// the printed resources are obtained through legal spaces. Earlier rounds
// may use trigger spaces with normal headless declines; the final round
// reserves its trigger for the staged Session action.
fn optional_tail_ready(assign: &[(usize, &str)], start: usize, trigger: Space) -> Game {
    let mut game = optional_tail_legal_deal(assign, start);
    for _ in 0..40 {
        if game.public.round == 4 && game.will_harvest_after_work() {
            assert!(game.legal_spaces().contains(&trigger));
            for &(seat, id) in assign {
                assert!(game.public.players[seat]
                    .played_cards
                    .iter()
                    .any(|card| card == id));
                match id {
                    "A159" => assert!(game.public.players[seat].supply.wood >= 1),
                    "A154" | "A158" => assert!(game.public.players[seat].supply.grain >= 1),
                    "A156" | "C152" => assert!(game.public.players[seat].supply.food >= 1),
                    _ => unreachable!(),
                }
            }
            return game;
        }
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let mut chosen = false;
        if let Some(&(_, id)) = assign.iter().find(|(owner, _)| *owner == seat) {
            if !game.public.players[seat]
                .played_cards
                .iter()
                .any(|card| card == id)
            {
                for space in [Space::Lessons, Space::ExtraLessons] {
                    if !legal.contains(&space) {
                        continue;
                    }
                    let mut trial = game.clone();
                    if trial
                        .apply(Action {
                            space,
                            detail: Detail::PlayOccupation {
                                card_id: id.to_owned(),
                            },
                        })
                        .is_ok()
                        && trial.pending().is_none()
                    {
                        game = trial;
                        chosen = true;
                        break;
                    }
                }
            }
        }
        if chosen {
            continue;
        }
        let player = &game.public.players[seat];
        let mut candidates = Vec::new();
        if assign.contains(&(seat, "A159")) && player.supply.wood == 0 {
            candidates.extend([Space::Forest, Space::Copse, Space::Grove]);
        }
        if (assign.contains(&(seat, "A154")) || assign.contains(&(seat, "A158")))
            && player.supply.grain == 0
        {
            candidates.push(Space::GrainSeeds);
        }
        if player.supply.food < 4 {
            candidates.extend([Space::DayLaborer, Space::Fishing, Space::TravelingPlayers]);
        }
        candidates.extend([
            Space::DayLaborer,
            Space::Forest,
            Space::ClayPit,
            Space::Hollow,
            Space::Copse,
            Space::Grove,
            Space::ResourceMarket,
            Space::GrainSeeds,
            Space::Farmland,
        ]);
        for space in legal.iter().copied() {
            if !candidates.contains(&space) {
                candidates.push(space);
            }
        }
        for space in candidates {
            if space == Space::MeetingPlace
                || matches!(space, Space::Lessons | Space::ExtraLessons)
                || (game.public.round == 4 && space == trigger)
                || !legal.contains(&space)
            {
                continue;
            }
            let mut trial = game.clone();
            if trial
                .apply(Action {
                    space,
                    detail: Detail::None,
                })
                .is_ok()
                && trial.pending().is_none()
            {
                game = trial;
                chosen = true;
                break;
            }
        }
        assert!(
            chosen,
            "no legal filler in R{} seat {seat}: {legal:?}",
            game.public.round
        );
    }
    panic!("did not reach the actual final worker in R4");
}

fn finish_optional_tail_harvest(session: &mut Session) {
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
    // With a CPU starting player, the Session may already have reached a new
    // R5 decision when the manual R4 harvest returns. Preserve that legitimate
    // live pause in replay, rather than using the completed-event-only helper.
    let public = session.game.public.clone();
    let pending = session.game.pending().cloned();
    let hash = session.game.state_hash();
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(session.game.public, public);
    assert_eq!(session.game.pending(), pending.as_ref());
    assert_eq!(session.game.state_hash(), hash);
    assert_eq!(session.export_save().unwrap(), save);
    let replay = Game::replay_with_setup_and_start_player_inner(
        session.game.config.clone(),
        (*session.game.card_set).clone(),
        session.game.log.initial_hands.clone(),
        session.game.log.initial_start_player_override,
        &session.game.log.events,
        pending.is_some(),
    )
    .unwrap();
    assert_eq!(replay.public, public);
    assert_eq!(replay.pending(), pending.as_ref());
    assert_eq!(replay.state_hash(), hash);
}

#[test]
fn a159_a156_web_reedbank_cpu_after_human_a159() {
    let game = optional_tail_ready(&[(0, "A159"), (2, "A156")], 2, Space::ReedBank);
    assert_eq!(game.public.active_player, 1);
    let owner_before = game.public.players[0].supply.clone();
    let buyer_before = game.public.players[2].supply.clone();
    let actor_before = game.public.players[1].supply.clone();
    let pile = game.public.accumulations[&Space::ReedBank];
    let action = Action {
        space: Space::ReedBank,
        detail: Detail::None,
    };
    for accept in [false, true] {
        // Independently demonstrate that the CPU follow-up really exists,
        // instead of testing a fixture where it cannot fire.
        let mut probe = game.clone();
        let Transition::Paused(first) = probe.apply_with_decisions(action.clone()).unwrap() else {
            panic!("expected real human A159");
        };
        assert_eq!(first.player, 0);
        let Transition::Paused(second) = preview_resume_post_work_sequence(
            &mut probe,
            action.space,
            PendingResolution::Custom {
                payload: json!({"accept": accept}),
            },
        )
        .unwrap() else {
            panic!("expected actual CPU A156 after A159");
        };
        assert_eq!(second.player, 2);
        assert!(second.a156_buyer_offer().is_some());

        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game.clone();
        assert!(session.try_cpu_candidate(&action));
        let first = session.view()["decision"].clone();
        assert_eq!(first["type"], "a159_joiner_of_the_sea");
        assert_eq!(first["actor"], 1);
        session
            .resolve_decision(&json!({"decision_id": first["decision_id"], "accept": accept}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("human/CPU tail must finish into manual feeding");
        };
        let projected = work.preview(&session.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.wood,
            owner_before.wood - u32::from(accept)
        );
        assert_eq!(
            projected.players[0].supply.food,
            owner_before.food + 3 * u32::from(accept)
        );
        assert_eq!(
            projected.players[1].supply.wood,
            actor_before.wood + u32::from(accept)
        );
        assert_eq!(projected.players[1].supply.reed, actor_before.reed + pile);
        assert_eq!(projected.players[2].supply.reed, buyer_before.reed);
        assert_eq!(projected.players[2].supply.food, buyer_before.food);
        finish_optional_tail_harvest(&mut session);
    }
}

#[test]
fn a154_web_final_worker_cpu_a159_prefix_then_human_a154() {
    let game = optional_tail_ready(&[(0, "A154"), (2, "A159")], 0, Space::Fishing);
    assert_eq!(game.public.active_player, 3);
    optional_tail_cpu_prefix_then_a154(game, Space::Fishing, "A159");
}

#[test]
fn a154_web_final_worker_cpu_c152_prefix_then_human_a154() {
    let game = optional_tail_ready(&[(0, "A154"), (2, "C152")], 0, Space::TravelingPlayers);
    assert_eq!(game.public.active_player, 3);
    optional_tail_cpu_prefix_then_a154(game, Space::TravelingPlayers, "C152");
}

fn optional_tail_cpu_prefix_then_a154(game: Game, space: Space, source: &str) {
    let action = Action {
        space,
        detail: Detail::None,
    };
    let owner_before = game.public.players[0].supply.clone();
    let cpu_before = game.public.players[2].supply.clone();
    let actor_before = game.public.players[3].supply.clone();
    let pile = game.public.accumulations[&space];
    let mut probe = game.clone();
    let Transition::Paused(first) = probe.apply_with_decisions(action.clone()).unwrap() else {
        panic!("expected actual CPU prefix");
    };
    assert_eq!(first.player, 2);
    match source {
        "A159" => assert!(first.a159_joiner_offer().is_some()),
        "C152" => assert!(matches!(
            &first.kind,
            PendingKind::C152PuppeteerInterrupt { .. }
        )),
        _ => unreachable!(),
    }
    let default = optional_tail_cpu_default(&first).expect("CPU prefix default");
    assert!(post_work_sequence_accepts_answer(&probe, space, &default));
    let Transition::Paused(second) =
        preview_resume_post_work_sequence(&mut probe, space, default).unwrap()
    else {
        panic!("CPU prefix must continue to human A154");
    };
    assert_eq!(second.player, 0);
    assert!(second.a154_paymaster_offer().is_some());

    for accept in [false, true] {
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game.clone();
        assert!(session.try_cpu_candidate(&action));
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "a154_paymaster");
        assert_eq!(decision["player"], 0);
        assert_eq!(decision["actor"], 3);
        session
            .resolve_decision(&json!({"decision_id": decision["decision_id"], "accept": accept}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("CPU/human prefix must finish into manual feeding");
        };
        let projected = work.preview(&session.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.grain,
            owner_before.grain - u32::from(accept)
        );
        assert_eq!(projected.players[0].bonus_points, i32::from(accept));
        assert_eq!(
            projected.players[3].supply.grain,
            actor_before.grain + u32::from(accept)
        );
        assert_eq!(projected.players[3].supply.food, actor_before.food + pile);
        assert_eq!(projected.players[2].supply.wood, cpu_before.wood);
        assert_eq!(projected.players[2].supply.food, cpu_before.food);
        finish_optional_tail_harvest(&mut session);
    }
}

#[test]
fn a158_web_final_worker_cpu_c152_prefix_preserves_human_exchange() {
    let game = optional_tail_ready(&[(0, "A158"), (2, "C152")], 0, Space::TravelingPlayers);
    assert_eq!(game.public.active_player, 3);
    let action = Action {
        space: Space::TravelingPlayers,
        detail: Detail::None,
    };
    let owner_before = game.public.players[0].supply.clone();
    let cpu_before = game.public.players[2].supply.clone();
    let actor_before = game.public.players[3].supply.clone();
    let pile = game.public.accumulations[&Space::TravelingPlayers];

    let mut probe = game.clone();
    let Transition::Paused(first) = probe.apply_with_decisions(action.clone()).unwrap() else {
        panic!("expected actual CPU C152 prefix");
    };
    assert_eq!(first.player, 2);
    assert!(matches!(
        &first.kind,
        PendingKind::C152PuppeteerInterrupt { .. }
    ));
    let decline = optional_tail_cpu_default(&first).unwrap();
    let Transition::Paused(second) =
        preview_resume_post_work_sequence(&mut probe, action.space, decline).unwrap()
    else {
        panic!("C152 must continue to the real A158 owner");
    };
    assert_eq!(second.player, 0);
    assert!(is_a158_web_offer(&second));

    for accept in [false, true] {
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game.clone();
        assert!(session.try_cpu_candidate(&action));
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "a158_culinary_artist");
        assert_eq!(decision["player"], 0);
        assert_eq!(decision["actor"], 3);
        assert!(decision["options"]
            .as_array()
            .unwrap()
            .iter()
            .any(|option| option["choice"] == "wheat" && option["food"] == 4));
        let choice = if accept { json!("wheat") } else { Value::Null };
        session
            .resolve_decision(&json!({"decision_id":decision["decision_id"],"a158_choice":choice}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("A158 choice must finish into manual feeding");
        };
        let projected = work.preview(&session.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.grain,
            owner_before.grain - u32::from(accept)
        );
        assert_eq!(
            projected.players[0].supply.food,
            owner_before.food + 4 * u32::from(accept)
        );
        assert_eq!(projected.players[2].supply, cpu_before);
        assert_eq!(projected.players[3].supply.food, actor_before.food + pile);
        finish_optional_tail_harvest(&mut session);
    }
}

#[test]
fn a156_web_final_worker_cpu_a159_prefix_accepts_the_actual_ui_field() {
    let game = optional_tail_ready(&[(0, "A156"), (2, "A159")], 0, Space::ReedBank);
    assert_eq!(game.public.active_player, 3);
    let action = Action {
        space: Space::ReedBank,
        detail: Detail::None,
    };
    let owner_before = game.public.players[0].supply.clone();
    let cpu_before = game.public.players[2].supply.clone();
    let actor_before = game.public.players[3].supply.clone();
    let pile = game.public.accumulations[&Space::ReedBank];
    let mut probe = game.clone();
    let Transition::Paused(first) = probe.apply_with_decisions(action.clone()).unwrap() else {
        panic!("expected actual CPU A159 prefix");
    };
    assert_eq!(first.player, 2);
    assert!(first.a159_joiner_offer().is_some());
    let decline = optional_tail_cpu_default(&first).unwrap();
    let Transition::Paused(second) =
        preview_resume_post_work_sequence(&mut probe, action.space, decline).unwrap()
    else {
        panic!("A159 must continue to the actual human A156");
    };
    assert_eq!(second.player, 0);
    assert!(second.a156_buyer_offer().is_some());

    for accept in [false, true] {
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game.clone();
        assert!(session.try_cpu_candidate(&action));
        let decision = session.view()["decision"].clone();
        assert_eq!(decision["type"], "a156_buyer");
        assert_eq!(decision["player"], 0);
        // The rendered browser button sends a156_accept, not accept.
        session
            .resolve_decision(&json!({"decision_id":decision["decision_id"],"a156_accept":accept}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &session.pending else {
            panic!("A156 choice must finish into manual feeding");
        };
        let projected = work.preview(&session.game, None).unwrap();
        assert_eq!(
            projected.players[0].supply.food,
            owner_before.food - u32::from(accept)
        );
        assert_eq!(
            projected.players[0].supply.reed,
            owner_before.reed + u32::from(accept)
        );
        assert_eq!(projected.players[2].supply, cpu_before);
        assert_eq!(
            projected.players[3].supply.food,
            actor_before.food + u32::from(accept)
        );
        assert_eq!(projected.players[3].supply.reed, actor_before.reed + pile);
        finish_optional_tail_harvest(&mut session);
    }
}
