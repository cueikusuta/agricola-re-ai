//! A081 一時保管庫 (Interim Storage) — Web canonical path.
//!
//! Spec: `data/bga-card-specs/A081.json`; contract cases
//! `data/bga-card-tests/A081.json` (`A081-normal`, `A081-kept`,
//! `A081-round-start`). The card reads: each time the owner uses a
//! clay/reed/stone accumulation space, stack 1 wood/clay/reed on the card
//! (Clay Pit and Hollow both store wood); at the start of rounds 7, 11 and
//! 14, move everything on the card into the owner's stock.
//!
//! These tests drive the effect through the ordinary Web entry point
//! (`Session::play` / `Session::harvest` / `Session::view`):
//!
//! * a real 4-player deal from the normal card pool carries A081 in the
//!   owner's minor-improvement hand (explicit deal control, real
//!   definitions via `card_set_for_game`),
//! * the owner pays the printed 2 food at the Meeting Place through the
//!   Web play path, after an invalid PlayMinor attempt is rejected
//!   atomically,
//! * every later owner action is a legal worker placement chosen from
//!   `legal_spaces`; CPU seats move through the session's own CPU advance,
//! * each own use of Clay Pit / Hollow / Reed Bank stacks exactly one
//!   wood / wood / clay regardless of the accumulated amount taken, and
//!   CPU seats' uses never change the card,
//! * the whole batch is released exactly once when round 7 starts (the
//!   `A081-kept` / `A081-round-start` transition), a deposit made in
//!   round 7 starts a new batch, and canonical save -> restore -> replay
//!   reproduces the public state at each checkpoint.
//!
//! The western/eastern quarries (reed deposits, legal from round 12),
//! the round 11 / 14 releases, the empty-card receipt and the forged-save
//! rejections stay pinned by the effect-level tests in
//! `src/cards/per_card/a081.rs`, which drive the same canonical engine
//! path (`Game::apply` / `Game::start_round`).

use super::replay::assert_session_replay;
use super::*;
use crate::cards::{card_set_for_game, CardKind};

const CARD: &str = "A081";

/// A 4-player card game dealt with A081 in seat 0's minor-improvement hand.
/// Hands are a partition of the normal pool, exactly as a lobby deal
/// slices it; A081 is swapped to the head of the minor roster so it lands
/// in seat 0's slice (same deal-control pattern as `c154_dealt_game`).
fn a081_dealt_game() -> Game {
    let set = card_set_for_game(4, true);
    assert!(
        set.definition(CARD).is_some(),
        "A081 must be in the 4-player pool"
    );
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    let a081_at = minors.iter().position(|id| id == CARD).unwrap();
    minors.swap(0, a081_at);
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let hands: Vec<Vec<String>> = (0..4)
        .map(|seat| {
            let mut hand = occupations[seat * 7..seat * 7 + 7].to_vec();
            hand.extend_from_slice(&minors[seat * 7..seat * 7 + 7]);
            hand
        })
        .collect();
    assert!(hands[0].iter().any(|id| id == CARD));
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 81,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("a real 4-player card deal with A081 dealt to seat 0")
}

fn session_from_game(game: Game) -> Session {
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session.pending = None;
    session
}

/// Goods stacked on seat 0's A081 as `[wood, clay, reed]`.
fn stored(game: &Game) -> [u32; 3] {
    let card = game
        .public
        .card_accumulations
        .get(&0)
        .and_then(|cards| cards.get(CARD));
    [
        card.and_then(|m| m.get(&Good::Wood)).copied().unwrap_or(0),
        card.and_then(|m| m.get(&Good::Clay)).copied().unwrap_or(0),
        card.and_then(|m| m.get(&Good::Reed)).copied().unwrap_or(0),
    ]
}

fn supply_wcr(game: &Game, seat: usize) -> [u32; 3] {
    let supply = &game.public.players[seat].supply;
    [supply.wood, supply.clay, supply.reed]
}

/// Index into `[wood, clay, reed]` of the good A081 stacks for `space`.
fn deposit_index(space: Space) -> Option<usize> {
    match space {
        Space::ClayPit | Space::Hollow => Some(0),
        Space::ReedBank => Some(1),
        Space::WesternQuarry | Space::EasternQuarry => Some(2),
        _ => None,
    }
}

/// Accumulation amount `space` pays out, split as `[wood, clay, reed]`
/// (stone and food takes are not tracked by the release arithmetic).
fn take_wcr(game: &Game, space: Space) -> [u32; 3] {
    let amount = game.public.accumulations.get(&space).copied().unwrap_or(0);
    [
        match space {
            Space::Forest | Space::Copse | Space::Grove => amount,
            _ => 0,
        },
        match space {
            Space::ClayPit | Space::Hollow => amount,
            _ => 0,
        },
        match space {
            Space::ReedBank => amount,
            _ => 0,
        },
    ]
}

fn add3(a: [u32; 3], b: [u32; 3]) -> [u32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Resolve the human harvest stages the driver can reach (feeding, then
/// breeding if it is ever offered). The driver never sows or keeps
/// animals, so no other harvest stage is expected.
fn settle_harvest(session: &mut Session) {
    loop {
        enum Next {
            Done,
            Feed,
            Breed,
        }
        let next = match &session.pending {
            None => Next::Done,
            Some(PendingHarvest::Feeding(_)) => Next::Feed,
            Some(PendingHarvest::Breeding(..)) => Next::Breed,
            Some(_) => panic!("unexpected harvest stage"),
        };
        match next {
            Next::Done => break,
            Next::Feed => {
                session
                    .harvest(&json!({ "feeding": FeedingPlan::default() }))
                    .expect("default feeding plan must settle the harvest");
            }
            Next::Breed => {
                let plan = {
                    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
                        panic!("breeding stage vanished");
                    };
                    let preview = work.preview(&session.game, Some(feeding)).unwrap();
                    BreedingPlan::simple(&preview.players[0])
                };
                session
                    .harvest(&json!({ "breeding": plan }))
                    .expect("simple breeding plan must settle the harvest");
            }
        }
    }
}

fn assert_no_foreign_counters(game: &Game) {
    for seat in 1..game.public.players.len() {
        let foreign = game
            .public
            .card_accumulations
            .get(&seat)
            .and_then(|cards| cards.get(CARD));
        assert!(
            foreign.is_none_or(|m| m.values().all(|&n| n == 0)),
            "seat {seat} must never hold A081 counters"
        );
    }
}

/// A081-normal / A081-kept / A081-round-start through the Web session:
/// own accumulation-space uses stack wood/clay/wood, CPU uses stack
/// nothing, and the batch held at the end of round 6 is released into
/// seat 0's stock exactly once at the start of round 7.
#[test]
fn a081_web_deposits_and_releases_the_round7_batch_via_session_play() {
    let game = a081_dealt_game();
    assert_eq!(game.public.round, 1);
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "the dealt starting food pays the printed cost"
    );
    let mut session = session_from_game(game);
    assert_eq!(session.game.public.active_player, 0);
    assert_eq!(stored(&session.game), [0, 0, 0]);

    // An invalid PlayMinor (wrong space) is rejected and settles nothing:
    // the staged clone is discarded, so the save bytes are unchanged.
    let saved = session.export_save().unwrap();
    assert!(session
        .play(&json!({
            "space": Space::Forest,
            "detail": Detail::PlayMinor { card_id: CARD.into() },
        }))
        .is_err());
    assert_eq!(session.export_save().unwrap(), saved);
    assert!(!session.game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));

    let mut played = false;
    let mut expected = [0u32; 3];
    let mut released_batch = [0u32; 3];
    let mut used_hollow = false;
    let mut preview_checked = false;
    let mut replay_checked = false;

    for _ in 0..250 {
        settle_harvest(&mut session);
        if session.game.public.round == 7 {
            break;
        }
        if session.game.public.active_player != 0 {
            session.advance_cpu().unwrap();
            continue;
        }
        assert!(
            session.game.pending().is_none(),
            "no engine decision is expected on this line, got {:?}",
            session.game.pending()
        );
        let (legal, food, family, round) = {
            let game = &session.game;
            (
                game.legal_spaces(),
                game.public.players[0].supply.food,
                u32::from(game.public.players[0].family),
                game.public.round,
            )
        };
        let has = |space: Space| legal.contains(&space);
        let first_legal = |spaces: &[Space]| spaces.iter().copied().find(|s| has(*s));

        // Pay for A081 at the first opportunity; otherwise keep the
        // family fed before the round-4 harvest, then prefer deposit
        // spaces, then plain accumulation fillers. Every space chosen
        // here is a plain take, so no decision can arise.
        let space = if !played && food >= 2 && has(Space::MeetingPlace) {
            Some(Space::MeetingPlace)
        } else if !played && food < 2 && has(Space::DayLaborer) {
            Some(Space::DayLaborer)
        } else if played && food < family && has(Space::Fishing) {
            Some(Space::Fishing)
        } else if played && food < family && has(Space::DayLaborer) {
            Some(Space::DayLaborer)
        } else if played {
            first_legal(&[
                Space::Hollow,
                Space::ClayPit,
                Space::ReedBank,
                Space::WesternQuarry,
                Space::EasternQuarry,
                Space::Fishing,
                Space::Forest,
                Space::Copse,
                Space::Grove,
                Space::TravelingPlayers,
                Space::DayLaborer,
            ])
        } else {
            first_legal(&[
                Space::Fishing,
                Space::DayLaborer,
                Space::Forest,
                Space::Copse,
                Space::Grove,
            ])
        }
        .unwrap_or_else(|| panic!("no whitelisted legal space in {legal:?} at round {round}"));

        let before_supply = supply_wcr(&session.game, 0);
        let before_food = session.game.public.players[0].supply.food;
        let take = take_wcr(&session.game, space);
        let deposit = if played { deposit_index(space) } else { None };
        let mut expected_after = expected;
        if let Some(index) = deposit {
            expected_after[index] += 1;
            if space == Space::Hollow {
                used_hollow = true;
            }
        }

        // Preview/commit agreement for the first deposit: applying the
        // same action to a cloned game (the probe) predicts exactly the
        // counters and stock the session commit then produces.
        if deposit.is_some() && !preview_checked {
            let mut preview = session.game.clone();
            preview
                .apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap_or_else(|e| panic!("preview apply of {space:?} failed: {e}"));
            assert_eq!(stored(&preview), expected_after, "preview counters");
            assert_eq!(
                supply_wcr(&preview, 0),
                add3(before_supply, take),
                "preview stock"
            );
            preview_checked = true;
        }

        if space == Space::MeetingPlace {
            session
                .play(&json!({
                    "space": Space::MeetingPlace,
                    "detail": Detail::PlayMinor { card_id: CARD.into() },
                }))
                .expect("Meeting Place must accept the dealt A081");
            played = true;
            assert!(
                session.game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == CARD),
                "A081 must reach the played area through the Web play path"
            );
            assert_eq!(
                session.game.public.players[0].supply.food,
                before_food - 2,
                "the printed 2-food cost is paid exactly once"
            );
        } else {
            session
                .play(&json!({ "space": space, "detail": Detail::None }))
                .unwrap_or_else(|e| panic!("session.play of {space:?} failed: {e}"));
        }
        assert_no_foreign_counters(&session.game);

        if session.game.public.round == 7 {
            // The batch (including a deposit made by this very action)
            // moves to the owner's stock at the round-7 start; timeouts
            // and CPU moves in between cannot add to seat 0's stack.
            released_batch = expected_after;
            assert_eq!(
                stored(&session.game),
                [0, 0, 0],
                "the card empties at the round-7 start"
            );
            assert_eq!(
                supply_wcr(&session.game, 0),
                add3(add3(before_supply, take), released_batch),
                "stock gains the take plus the whole released batch"
            );
            break;
        }

        assert_eq!(
            stored(&session.game),
            expected_after,
            "own {space:?} use stacks exactly one good; CPU uses stack nothing"
        );
        assert_eq!(
            supply_wcr(&session.game, 0),
            add3(before_supply, take),
            "stock changes only by the space take"
        );
        expected = expected_after;

        if let Some(index) = deposit {
            // The Web view serializes the same counters the engine holds.
            let view = session.view();
            let good = ["wood", "clay", "reed"][index];
            assert_eq!(
                view["public"]["card_accumulations"]["0"][CARD][good],
                json!(expected[index]),
                "view must expose the stacked {good}"
            );
        }
        if deposit.is_some() && !replay_checked {
            assert_session_replay(&mut session);
            replay_checked = true;
        }
    }

    assert!(played, "A081 was played during the session line");
    assert!(preview_checked, "a deposit preview was compared to commit");
    assert!(replay_checked, "a mid-game save/restore/replay was checked");
    assert!(used_hollow, "the 3/4-player Hollow deposit path was used");
    assert_eq!(
        session.game.public.round, 7,
        "the line reaches the round-7 release"
    );
    assert!(
        released_batch[0] >= 1 && released_batch.iter().sum::<u32>() >= 2,
        "a non-empty batch is released, got {released_batch:?}"
    );
    assert_session_replay(&mut session);

    // A deposit in round 7 itself belongs to the next batch: stacking one
    // more good must not release or alter the earlier release.
    settle_harvest(&mut session);
    if session.game.public.active_player != 0 {
        session.advance_cpu().unwrap();
    }
    let legal = session.game.legal_spaces();
    let space = [
        Space::ClayPit,
        Space::Hollow,
        Space::ReedBank,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .expect("a deposit space is legal in round 7");
    let index = deposit_index(space).unwrap();
    let mut new_batch = [0u32; 3];
    new_batch[index] = 1;
    session
        .play(&json!({ "space": space, "detail": Detail::None }))
        .unwrap_or_else(|e| panic!("round-7 deposit {space:?} failed: {e}"));
    assert_eq!(
        stored(&session.game),
        new_batch,
        "the round-7 deposit starts a fresh batch"
    );
    assert_no_foreign_counters(&session.game);
    assert_session_replay(&mut session);
}
