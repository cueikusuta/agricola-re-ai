//! Test-only setup for the live D149 臨時労働者 (Casual Worker) interrupt.
//!
//! D149 remains out of the normal deal pool (`registry::
//! has_unwired_gameplay_effect` still holds every OtherPlayerInterruptCard
//! kind outside the live-dispatch allowlist), so these fixtures deal an
//! explicit hand containing the real card plus inert filler definitions.
//! Every setup action goes through the engine: no player resources, farms,
//! played areas, or round state are injected directly.
//!
//! Geometry: D149 fires when ANOTHER player uses one of the two Quarry
//! accumulation spaces (石切り場). The 2016 revised deck deals `WesternQuarry`
//! in stage 2, so a four-player game can only reveal it from round five on.
//! The prologue therefore plays rounds one through four on ordinary board
//! spaces (the owner plays D149 on the free round-one Lessons action, and the
//! acting seat takes Meeting Place in round three so it starts round four),
//! lets the round-four harvest run through the normal engine path, and then
//! stops on the acting seat's first round-five turn. The seeded deck is only
//! retried until round five reveals WesternQuarry; every setup action itself
//! is deterministic.

use crate::cards::{card_set_full_catalog, CardDefinition, CardKind, CardSet, PostPlayDestination};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, RoundCard, Space};

/// The real card under test plus the inert fillers' source catalog.
const REAL_CARDS: [&str; 1] = ["D149"];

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

/// Build a minimal valid four-player catalog: the real D149 definition plus
/// effect-free filler occupations and minor improvements, so no unrelated
/// decision can open during setup.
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
                id: format!("D149FIXTURE{kind:?}{index}"),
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

/// Give every seat exactly seven occupations and seven minor improvements;
/// D149 sits in the owner's hand.
fn explicit_hands(set: &CardSet, holder: usize) -> Result<Vec<Vec<String>>, String> {
    if holder >= 4 {
        return Err("D149 fixture requires a four-player seat".into());
    }
    if set.definition("D149").is_none() {
        return Err("fixture catalog is missing D149".into());
    }
    let mut hands = vec![Vec::new(); 4];
    hands[holder].push("D149".to_owned());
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

/// The exact clockwise setup schedule for rounds one through four. Every
/// space is a plain board space (never a revealed round-card action), all
/// spaces are distinct within a round, and no optional effect can open a
/// decision. Meeting Place in round three hands the start-player token to the
/// acting seat, so round four begins with the actor.
fn setup_round_actions(
    round: u8,
    owner: usize,
    actor: usize,
    holder: usize,
) -> Result<Vec<(usize, Action)>, String> {
    let filler_one = (owner + 2) % 4;
    let filler_two = (owner + 3) % 4;
    let actions = match round {
        1 if holder == owner => vec![
            (owner, occupation(Space::Lessons, "D149")),
            (actor, simple(Space::Forest)),
            (filler_one, simple(Space::Grove)),
            (filler_two, simple(Space::DayLaborer)),
            (owner, simple(Space::ResourceMarket)),
            (actor, simple(Space::GrainSeeds)),
            (filler_one, simple(Space::ReedBank)),
            (filler_two, simple(Space::Copse)),
        ],
        // Self-use fixture: the acting seat holds the card and plays it on its
        // own round-one Lessons turn.
        1 if holder == actor => vec![
            (owner, simple(Space::Forest)),
            (actor, occupation(Space::Lessons, "D149")),
            (filler_one, simple(Space::Grove)),
            (filler_two, simple(Space::DayLaborer)),
            (owner, simple(Space::ResourceMarket)),
            (actor, simple(Space::GrainSeeds)),
            (filler_one, simple(Space::ReedBank)),
            (filler_two, simple(Space::Copse)),
        ],
        1 => return Err("the D149 fixture only holds the card at a scheduled seat".into()),
        2 => vec![
            (owner, simple(Space::ResourceMarket)),
            (actor, simple(Space::Forest)),
            (filler_one, simple(Space::GrainSeeds)),
            (filler_two, simple(Space::Hollow)),
            (owner, simple(Space::Fishing)),
            (actor, simple(Space::DayLaborer)),
            (filler_one, simple(Space::Copse)),
            (filler_two, simple(Space::Grove)),
        ],
        3 => vec![
            (owner, simple(Space::Hollow)),
            (actor, simple(Space::TravelingPlayers)),
            (filler_one, simple(Space::ResourceMarket)),
            (filler_two, simple(Space::GrainSeeds)),
            (owner, simple(Space::DayLaborer)),
            // Meeting Place transfers the start-player token to the actor.
            (actor, simple(Space::MeetingPlace)),
            (filler_one, simple(Space::Forest)),
            (filler_two, simple(Space::Grove)),
        ],
        4 => vec![
            (actor, simple(Space::DayLaborer)),
            (filler_one, simple(Space::TravelingPlayers)),
            (filler_two, simple(Space::Fishing)),
            (owner, simple(Space::Grove)),
            (actor, simple(Space::GrainSeeds)),
            (filler_one, simple(Space::Copse)),
            (filler_two, simple(Space::Hollow)),
            (owner, simple(Space::ClayPit)),
        ],
        _ => return Err(format!("unexpected setup round {round}")),
    };
    Ok(actions)
}

fn play_setup_round(
    game: &mut Game,
    owner: usize,
    actor: usize,
    holder: usize,
    round: u8,
) -> Result<(), String> {
    for (seat, action) in setup_round_actions(round, owner, actor, holder)? {
        apply_setup_action(game, seat, action)?;
    }
    if game.public.round != round + 1 {
        return Err(format!("round {round} did not advance exactly one round"));
    }
    Ok(())
}

/// The acting seat holds the start-player token (its round-three Meeting Place
/// use handed it over), so round five opens on the actor's first placement with
/// every seat still unplaced. WesternQuarry was only just revealed and is
/// therefore still unused.
fn reach_actor_turn(game: &Game, owner: usize, actor: usize) -> Result<(), String> {
    if owner >= 4 {
        return Err("the D149 fixture needs a four-player owner seat".into());
    }
    if game.public.round != 5
        || game.public.start_player != actor
        || game.public.active_player != actor
        || game.public.workers_placed.iter().any(|placed| *placed != 0)
        || game.will_harvest_after_work()
    {
        return Err("fixture did not reach the actor's first round-five turn".into());
    }
    if !game.public.revealed.contains(&RoundCard::WesternQuarry)
        || game.public.used.contains(&Space::WesternQuarry)
    {
        return Err("WesternQuarry is not a usable round-five space".into());
    }
    Ok(())
}

/// Round-card space of the trigger: the first Quarry revealed this game.
pub(crate) fn trigger_space() -> Space {
    Space::WesternQuarry
}

/// The genuine trigger action: the acting seat uses WesternQuarry.
pub(crate) fn quarry_action() -> Action {
    simple(trigger_space())
}

/// A plain non-trigger action on the same turn (Day Laborer), used to prove
/// the interrupt does not fire on other spaces.
pub(crate) fn non_trigger_action() -> Action {
    simple(Space::DayLaborer)
}

fn try_fixture(
    set: &CardSet,
    hands: &[Vec<String>],
    owner: usize,
    holder: usize,
    seed: u64,
) -> Result<(Game, usize), String> {
    let actor = (owner + 1) % 4;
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

    // The constructor has already revealed round one, so the reveal order is
    // `revealed` followed by the reversed hidden deck (round start pops from
    // the deck's tail). Index four is the round-five card.
    let mut upcoming = game.public.revealed.clone();
    upcoming.extend(game.hidden_round_deck.iter().rev().copied());
    if game.public.revealed.len() != 1 || upcoming.get(4) != Some(&RoundCard::WesternQuarry) {
        return Err("seed does not reveal WesternQuarry in round five".into());
    }

    for round in 1..=4 {
        play_setup_round(&mut game, owner, actor, holder, round)?;
    }
    if game.public.round != 5 {
        return Err("the round-four harvest did not advance to round five".into());
    }
    reach_actor_turn(&game, owner, actor)?;

    if !game.public.players[holder]
        .played_cards
        .iter()
        .any(|id| id == "D149")
    {
        return Err("fixture did not play D149".into());
    }
    game.validate_action(&quarry_action())?;
    // The same turn has a legal non-trigger action, so the negative case runs
    // on the identical state.
    game.validate_action(&non_trigger_action())?;
    Ok((game, actor))
}

fn build(owner: usize, holder: usize) -> (Game, usize) {
    assert!(owner < 4, "D149 fixture needs a four-player seat");
    let set = fixture_card_set();
    let hands = explicit_hands(&set, holder).expect("valid D149 explicit hands");
    let mut last_error = "no seed reveals WesternQuarry in round five".to_owned();
    for seed in 1u64..=512 {
        match try_fixture(&set, &hands, owner, holder, seed) {
            Ok(fixture) => return fixture,
            Err(error) if error == "seed does not reveal WesternQuarry in round five" => {}
            Err(error) => last_error = format!("seed {seed}: {error}"),
        }
    }
    panic!("no seed produced a legal D149 fixture for owner {owner}: {last_error}");
}

/// Build a four-player game immediately before another seat's round-five
/// WesternQuarry use, with D149 already in `owner`'s played area. Only the
/// deck seed is retried.
pub(crate) fn game_before_quarry(owner: usize) -> (Game, usize) {
    build(owner, owner)
}

/// Same game, but the ACTING seat owns D149: its own Quarry use must not fire
/// the card (printed ほかのプレイヤー).
pub(crate) fn game_before_own_quarry(owner: usize) -> (Game, usize) {
    build(owner, (owner + 1) % 4)
}
