//! Test-only setup for the live C167 Fencing interrupt.
//!
//! C167 remains out of the normal deal pool. These fixtures use a dedicated
//! explicit hand containing the real cards needed by the scenarios and inert
//! filler definitions. Every setup action is applied by the engine; no
//! player resources, farms, played areas, or round state are injected directly.
//!
//! The owner starts rounds one through three. The owner plays C167 on the
//! first occupation's free Lessons action in round one; the actor plays B094
//! on Lessons in round two, also for free. The actor uses Meeting Place in
//! round three so the actor starts round four. Round four is selected by the
//! normal seeded deck until Fencing is its round card. The scripted regular
//! spaces also provide enough stored food/grain for every round's feeding.
//!
//! In the ordinary fixture Fencing is the actor's first of two placements, so
//! B094's optional follow-up remains available after C167. In the final-worker
//! fixture the actor uses Day Laborer and then plays E125, gaining a round-only
//! third placement. The other seats then finish their turns and Fencing is
//! consequently the actor's third and final placement, immediately before the
//! round-four harvest.

use crate::cards::{card_set_full_catalog, CardDefinition, CardKind, CardSet, PostPlayDestination};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, RoundCard, Space};

const REAL_CARDS: [&str; 4] = ["C167", "B094", "E125", "D083"];

/// Quote a real, affordable fence proposal instead of assuming a farm cell or
/// wood amount. The actor has no pastures in these fixtures, so the preferred
/// proposal is a single-cell pasture; the fallback also supports a split.
pub(crate) fn fencing_action(game: &Game) -> Action {
    let proposals = game.fence_hints().proposals;
    let proposal = proposals
        .iter()
        .find(|proposal| {
            proposal.occupancy.is_none()
                && proposal.pastures.len() == 1
                && proposal.pastures[0].len() == 1
        })
        .or_else(|| {
            proposals
                .iter()
                .find(|proposal| proposal.occupancy.is_none())
        })
        .or_else(|| proposals.first())
        .cloned()
        .expect("C167 fixture requires an affordable legal fencing proposal");
    let detail = match proposal.occupancy {
        Some(occupancy) => Detail::FenceDetailed {
            pastures: proposal.pastures,
            occupancy,
        },
        None => Detail::Fence {
            pastures: proposal.pastures,
        },
    };
    Action {
        space: Space::Fencing,
        detail,
    }
}

fn simple(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn occupation(space: Space, card_id: &str) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    }
}

fn occupation_choice(space: Space, card_id: &str, option: usize) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupationChoice {
            card_id: card_id.to_owned(),
            option,
        },
    }
}

fn minor_choice(space: Space, card_id: &str, option: usize) -> Action {
    Action {
        space,
        detail: Detail::PlayMinorChoice {
            card_id: card_id.to_owned(),
            option,
        },
    }
}

/// Build a minimal valid four-player catalog. The real cards supply the
/// behavior under test; the remaining cards have no effects and therefore
/// cannot open unrelated decisions during setup.
fn fixture_card_set() -> CardSet {
    let catalog = card_set_full_catalog();
    let mut definitions = REAL_CARDS
        .iter()
        .map(|id| {
            catalog
                .definition(id)
                .unwrap_or_else(|| panic!("full catalog is missing {id}"))
                .clone()
        })
        .collect::<Vec<_>>();
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let present = definitions.iter().filter(|card| card.kind == kind).count();
        for index in 0..(7 * 4 - present) {
            definitions.push(CardDefinition {
                id: format!("C167FIXTURE{kind:?}{index}"),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                use_limit: None,
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    CardSet::new(definitions)
}

/// Give every seat exactly seven occupations and seven minor improvements.
/// C167, B094, E125, and D083 are the real cards in these hands.
fn explicit_hands(set: &CardSet, owner: usize, actor: usize) -> Result<Vec<Vec<String>>, String> {
    if owner == actor || owner >= 4 || actor >= 4 {
        return Err("C167 fixture requires two distinct four-player seats".into());
    }
    for id in REAL_CARDS {
        if set.definition(id).is_none() {
            return Err(format!("fixture catalog is missing {id}"));
        }
    }

    let mut hands = vec![Vec::new(); 4];
    hands[owner].push("C167".to_owned());
    hands[actor].push("B094".to_owned());
    hands[actor].push("E125".to_owned());
    // D083 stays in hand in the ordinary fixtures. The separate earlier-pause
    // fixture plays it in round three to pause on the round-four Fencing use.
    hands[actor].push("D083".to_owned());

    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !REAL_CARDS.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            let needed = 7usize
                .checked_sub(reserved)
                .ok_or_else(|| format!("seat {seat} has too many scripted {kind:?} cards"))?;
            hand.extend(pool.by_ref().take(needed).map(|card| card.id.clone()));
        }
    }
    if hands.iter().any(|hand| hand.len() != 14) {
        return Err("fixture catalog could not fill explicit four-player hands".into());
    }
    Ok(hands)
}

fn apply_setup_action(game: &mut Game, expected_seat: usize, action: Action) -> Result<(), String> {
    if game.public.active_player != expected_seat {
        return Err(format!(
            "fixture expected seat {expected_seat}, but seat {} is active",
            game.public.active_player
        ));
    }
    game.apply(action.clone())
        .map_err(|error| format!("fixture action {action:?} failed: {error}"))?;
    if game.has_pending() {
        return Err(format!(
            "fixture action {action:?} left an unrelated decision"
        ));
    }
    Ok(())
}

/// The exact clockwise setup schedule for rounds one through three. All
/// spaces are distinct within a round; accumulation resets at each boundary.
fn setup_round_actions(
    round: u8,
    owner: usize,
    actor: usize,
    with_d083: bool,
) -> Result<Vec<(usize, Action)>, String> {
    let filler_one = (owner + 2) % 4;
    let filler_two = (owner + 3) % 4;
    let actions = match round {
        1 => vec![
            (owner, occupation(Space::Lessons, "C167")),
            (actor, simple(Space::Forest)),
            (filler_one, simple(Space::Grove)),
            (filler_two, simple(Space::DayLaborer)),
            (owner, simple(Space::ResourceMarket)),
            (actor, simple(Space::GrainSeeds)),
            (filler_one, simple(Space::ReedBank)),
            (filler_two, simple(Space::Copse)),
        ],
        2 => vec![
            (owner, simple(Space::ResourceMarket)),
            (actor, occupation(Space::Lessons, "B094")),
            (filler_one, simple(Space::GrainSeeds)),
            (filler_two, simple(Space::Hollow)),
            (owner, simple(Space::Fishing)),
            (actor, simple(Space::Forest)),
            (filler_one, simple(Space::DayLaborer)),
            (filler_two, simple(Space::Copse)),
        ],
        3 => {
            let actor_meeting = if with_d083 {
                // The actor has one grain from round one; option one pays
                // D083's alternative cost without spending stored food.
                minor_choice(Space::MeetingPlace, "D083", 1)
            } else {
                // Meeting Place also transfers the start-player token to the
                // actor for the round-four fixture.
                simple(Space::MeetingPlace)
            };
            vec![
                (owner, simple(Space::Hollow)),
                (actor, simple(Space::TravelingPlayers)),
                (filler_one, simple(Space::ResourceMarket)),
                (filler_two, simple(Space::GrainSeeds)),
                (owner, simple(Space::DayLaborer)),
                (actor, actor_meeting),
                (filler_one, simple(Space::Forest)),
                (filler_two, simple(Space::Grove)),
            ]
        }
        _ => return Err(format!("unexpected setup round {round}")),
    };
    Ok(actions)
}

fn play_setup_round(
    game: &mut Game,
    owner: usize,
    actor: usize,
    round: u8,
    with_d083: bool,
) -> Result<(), String> {
    for (seat, action) in setup_round_actions(round, owner, actor, with_d083)? {
        apply_setup_action(game, seat, action)?;
    }
    if game.public.round != round + 1 {
        return Err(format!("round {round} did not advance exactly one round"));
    }
    Ok(())
}

/// Round-four actions before the actor's final Fencing placement. Meeting
/// Place made the actor the start player, so turns run actor, filler one,
/// filler two, owner. Day Laborer precedes E125's one-food Lessons fee and
/// supplies the actor's feeding food; E125's wood choice is index zero. All
/// other actions are regular spaces; Vegetable Seeds is a revealed round-card
/// action and is deliberately not used in this early-round fixture.
fn final_round_actions(owner: usize, actor: usize) -> Vec<(usize, Action)> {
    let filler_one = (owner + 2) % 4;
    let filler_two = (owner + 3) % 4;
    vec![
        (actor, simple(Space::DayLaborer)),
        (filler_one, simple(Space::TravelingPlayers)),
        (filler_two, simple(Space::Fishing)),
        (owner, simple(Space::Grove)),
        (actor, occupation_choice(Space::Lessons, "E125", 0)),
        (filler_one, simple(Space::GrainSeeds)),
        (filler_two, simple(Space::Copse)),
        (owner, simple(Space::Hollow)),
    ]
}

fn prepare_ordinary_trigger(game: &Game, owner: usize, actor: usize) -> Result<(), String> {
    if game.public.round != 4
        || game.public.start_player != actor
        || game.public.active_player != actor
        || game.public.workers_placed[actor] != 0
        || game.public.work_quota[actor] != 2
        || game.will_harvest_after_work()
    {
        return Err("ordinary fixture did not reach the actor's first round-four turn".into());
    }
    if game.public.players[owner].supply.get(Good::Food) < 1 {
        return Err("C167 owner cannot afford even a sheep".into());
    }
    Ok(())
}

fn prepare_final_worker_trigger(game: &mut Game, owner: usize, actor: usize) -> Result<(), String> {
    for (seat, action) in final_round_actions(owner, actor) {
        apply_setup_action(game, seat, action)?;
    }
    if game.public.round != 4
        || game.public.start_player != actor
        || game.public.active_player != actor
        || game.public.workers_placed[actor] != 2
        || game.public.work_quota[actor] != 3
        || !game.will_harvest_after_work()
    {
        return Err("final-worker fixture did not reach the final harvest placement".into());
    }
    for (seat, player) in game.public.players.iter().enumerate() {
        let hints = crate::hints::feeding_hints(player);
        // The fixture has no livestock; include the grain and vegetables it
        // deliberately gathers as well as stored food in the feasibility
        // check. This mirrors the sources SimpleHarvestDetails can use.
        let available = hints.options.iter().fold(0u32, |total, option| {
            total.saturating_add(option.available.saturating_mul(option.food_each))
        });
        if available < hints.owed_food {
            return Err(format!(
                "seat {seat} cannot feed at the round-four harvest: {available} food-equivalent for {} owed",
                hints.owed_food
            ));
        }
    }
    Ok(())
}

fn try_fixture(
    set: &CardSet,
    hands: &[Vec<String>],
    owner: usize,
    actor: usize,
    final_worker: bool,
    with_d083: bool,
    seed: u64,
) -> Result<(Game, usize), String> {
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        set.clone(),
        hands.to_vec(),
        owner,
    )?;

    // The constructor has revealed round one. The reversed hidden deck is in
    // reveal order, so index three is the round-four card. No deck or public
    // state is mutated after construction, preserving save/replay integrity.
    let mut upcoming = game.public.revealed.clone();
    upcoming.extend(game.hidden_round_deck.iter().rev().copied());
    if upcoming.get(3) != Some(&RoundCard::Fencing) {
        return Err("seed does not reveal Fencing in round four".into());
    }

    for round in 1..=3 {
        play_setup_round(&mut game, owner, actor, round, with_d083)?;
    }
    if final_worker {
        prepare_final_worker_trigger(&mut game, owner, actor)?;
    } else {
        prepare_ordinary_trigger(&game, owner, actor)?;
    }

    if !game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == "C167")
        || !game.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "B094")
        || (final_worker
            && !game.public.players[actor]
                .played_cards
                .iter()
                .any(|id| id == "E125"))
        || (with_d083
            && !game.public.players[actor]
                .played_cards
                .iter()
                .any(|id| id == "D083"))
    {
        return Err("fixture did not play all required cards".into());
    }
    // `fence_hints` includes B094's guaranteed pre-placement wood income.
    // Check that at least one real proposal is affordable instead of assuming
    // a fixed farm-cell cost; the ordinary and final-worker fixtures have
    // different wood totals before Fencing.
    if game.fence_hints().proposals.is_empty() {
        return Err("actor cannot pay for a legal fencing proposal with B094 income".into());
    }
    game.validate_action(&fencing_action(&game))?;
    Ok((game, actor))
}

/// Build a four-player game immediately before the requested C167 trigger.
/// Only the deck seed is retried; setup actions themselves are deterministic.
pub(crate) fn game_before_fencing(owner: usize, final_worker: bool) -> (Game, usize) {
    build_fencing_fixture(owner, final_worker, false)
}

fn build_fencing_fixture(owner: usize, final_worker: bool, with_d083: bool) -> (Game, usize) {
    assert!(owner < 4);
    let actor = (owner + 1) % 4;
    let set = fixture_card_set();
    let hands = explicit_hands(&set, owner, actor).expect("valid C167 explicit hands");
    let mut last_error = "no seed reveals Fencing in round four".to_owned();
    for seed in 1u64..=512 {
        match try_fixture(&set, &hands, owner, actor, final_worker, with_d083, seed) {
            Ok(fixture) => return fixture,
            Err(error) if error == "seed does not reveal Fencing in round four" => {}
            Err(error) => last_error = format!("seed {seed}: {error}"),
        }
    }
    panic!(
        "no seed produced a legal C167 fixture for owner {owner}, final_worker={final_worker}, D083={with_d083}: {last_error}"
    );
}

/// Non-final Fencing with D083's animal-placement pause preceding C167. The
/// regression resolves D083, then C167, then B094, and verifies replay.
pub(crate) fn game_before_earlier_pause_c167(owner: usize) -> (Game, usize) {
    build_fencing_fixture(owner, false, true)
}

/// Final-worker Fencing with D083's animal-placement pause preceding C167.
/// The recorded D083 answer must survive the Web staged-save round trip.
pub(crate) fn game_before_earlier_pause_c167_final(owner: usize) -> (Game, usize) {
    build_fencing_fixture(owner, true, true)
}
