//! C019 耕運鋤 (Swing Plow) — card-tile stacking and the Farmland plow.
//!
//! Printed card (agricola.cloudfree.jp ?p=3070): minor improvement, 3 wood,
//! 0 points, prerequisite 3 occupations played. On play, 4 field tiles are
//! stacked on the card. Each use of Farmland may plow up to 2 of them onto the
//! farm (optional). Every plowed field consumes one card tile.
//!
//! These tests drive the real dispatcher (`dispatch_after_worker` +
//! `resolve_pending_and_resume`) and the real play path (`cards::play`), and
//! assert the ledger moves, not merely that the handlers return `Ok`.

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{
    apply_on_play_effects, can_play, play, verified_band_c_cards, CardDefinition, CardEffect,
    CardKind, CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Player, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

/// The band-C pool, minus the cards printed for 3+ players only: the two-seat
/// projection rejects a set whose only effects are player-count guarded (C142),
/// which would make `Game::with_cards` fail before the fixture starts.
fn two_player_band_c() -> Vec<CardDefinition> {
    verified_band_c_cards()
        .into_iter()
        .filter(|card| {
            !card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(min),
                    } if *min > 2
                )
            })
        })
        .collect()
}

/// The band-C pool is one card short of the dealable minimum: `CardSet::validate`
/// needs seven cards of EACH kind per seat, and band C holds only a handful of
/// occupations. Pad with inert filler definitions so the fixture's set is a
/// legal deck (same convention as `band_c::production_definitions`).
fn padded(definitions: Vec<CardDefinition>) -> CardSet {
    let mut definitions = definitions;
    for (prefix, kind) in [
        ("M9X", CardKind::MinorImprovement),
        ("O9X", CardKind::Occupation),
    ] {
        let have = definitions.iter().filter(|card| card.kind == kind).count();
        for i in 0..(14usize.saturating_sub(have)) {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("{prefix}{i}"),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    CardSet { definitions }
}

fn c019_set() -> CardSet {
    padded(two_player_band_c())
}

/// An occupation that satisfies C019's "3 occupations played" prerequisite.
fn occupation(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_string(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A player holding C019 in hand with three occupations already played.
fn player_ready_to_play() -> Player {
    let mut player = Player::new(0, 0);
    player.supply.wood = 3;
    for id in ["O1", "O2", "O3"] {
        player.played_cards.push(id.to_string());
    }
    player
}

/// The bare `c019_set()` plus three occupation definitions: needed by the
/// playability tests (C019's prerequisite counts occupations that have their
/// definition in the set).
fn set_with_occupations() -> CardSet {
    let mut definitions = two_player_band_c();
    definitions.extend([occupation("O1"), occupation("O2"), occupation("O3")]);
    padded(definitions)
}

#[test]
fn c019_costs_three_wood_and_requires_three_occupations() {
    let set = set_with_occupations();
    let card = set.definition("C019").expect("C019 is implemented");
    assert_eq!(card.cost, vec![(agricola_re_ai::model::Good::Wood, 3)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.kind, CardKind::MinorImprovement);

    // Two occupations are not enough.
    let mut two = Player::new(0, 0);
    two.supply.wood = 3;
    two.played_cards.push("O1".into());
    two.played_cards.push("O2".into());
    assert!(
        !can_play(&set, card, &two, 0, 1),
        "C019 must not be playable with 2 occupations"
    );

    // Three occupations but two wood are not enough.
    let mut poor = player_ready_to_play();
    poor.supply.wood = 2;
    assert!(
        !can_play(&set, card, &poor, 0, 1),
        "C019 must not be playable with 2 wood"
    );

    let mut ready = player_ready_to_play();
    assert!(can_play(&set, card, &ready, 0, 1));
    let mut hand = vec!["C019".to_string()];
    play(
        &set,
        &mut hand,
        &mut ready,
        "C019",
        CardKind::MinorImprovement,
        0,
        1,
    )
    .expect("C019 plays");
    assert_eq!(ready.supply.wood, 0, "the 3 wood cost is paid");
    assert_eq!(
        ready.card_field_tiles.get("C019").copied(),
        Some(4),
        "4 field tiles are stacked on the card at play"
    );
}

#[test]
fn c019_stacking_is_idempotent_per_card() {
    let set = set_with_occupations();
    let mut player = player_ready_to_play();
    apply_on_play_effects(&set, &mut player, "C019").expect("apply C019");
    assert_eq!(player.card_field_tiles.get("C019").copied(), Some(4));
    // A resumed Before phase must not duplicate the printed tiles.
    apply_on_play_effects(&set, &mut player, "C019").expect("apply C019 again");
    assert_eq!(
        player.card_field_tiles.get("C019").copied(),
        Some(4),
        "the printed stack is a value, not an accumulating counter"
    );
}

/// A player owning C019 with `tiles` field tiles left on the card.
fn plow_fixture(tiles: u32) -> Player {
    let mut player = Player::new(0, 0);
    player.played_cards.push("C019".to_string());
    player.card_field_tiles.insert("C019".to_string(), tiles);
    player
}

/// Run the real after-worker chain for `actor` on `space` over a bare player
/// list, returning the transition. Nothing is committed: this is the
/// offer-shape probe (the production path below drives a real `Game`).
fn dispatch_players(
    set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    pending: &mut Option<agricola_re_ai::pending::PendingDecision>,
) -> Transition {
    let mut cards = Default::default();
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut budget = 100u32;
    let mut uses = std::collections::BTreeMap::new();
    let mut uses_game = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let used = std::collections::BTreeSet::new();
    let accumulations = std::collections::BTreeMap::new();
    let animal_accumulations = std::collections::BTreeMap::new();
    dispatch_after_worker(
        set,
        actor,
        space,
        &mut cards,
        players,
        &mut market,
        &mut well,
        1,
        actor,
        &used,
        &accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        pending,
        false,
    )
    .expect("after-worker dispatch")
}

fn plow_sites(pending: &agricola_re_ai::pending::PendingDecision) -> (Vec<usize>, u32) {
    match &pending.kind {
        PendingKind::PlowFields {
            valid_sites,
            amount,
            ..
        } => (valid_sites.clone(), *amount),
        other => panic!("expected PlowFields, got {other:?}"),
    }
}

fn offline_players(tiles: u32) -> [Player; 2] {
    [plow_fixture(tiles), Player::new(1, 0)]
}

#[test]
fn c019_farmland_use_offers_at_most_two_plows() {
    let set = c019_set();
    let mut players = offline_players(4);
    let mut pending = None;
    let transition = dispatch_players(&set, 0, Space::Farmland, &mut players, &mut pending);
    let Transition::Paused(pending) = transition else {
        panic!("C019 must offer the optional plow on a Farmland use");
    };
    let (sites, amount) = plow_sites(&pending);
    assert_eq!(amount, 2, "at most 2 field tiles per Farmland use");
    assert!(
        sites.len() >= 2,
        "an empty 15-cell farm offers plenty of plow sites"
    );
    assert_eq!(pending.player, 0, "the card owner decides");
}

#[test]
fn c019_offers_only_the_tiles_left_on_the_card() {
    let set = c019_set();
    let mut players = offline_players(1);
    let mut pending = None;
    let transition = dispatch_players(&set, 0, Space::Farmland, &mut players, &mut pending);
    let Transition::Paused(pending) = transition else {
        panic!("one tile left must still offer one plow");
    };
    let (_, amount) = plow_sites(&pending);
    assert_eq!(amount, 1, "only one tile is left on the card");
}

#[test]
fn c019_does_not_trigger_on_other_spaces() {
    let set = c019_set();
    for space in [Space::Forest, Space::ClayPit, Space::DayLaborer] {
        let mut players = offline_players(4);
        let mut pending = None;
        let transition = dispatch_players(&set, 0, space, &mut players, &mut pending);
        assert!(
            !matches!(transition, Transition::Paused(_)),
            "C019 must not fire on {space:?}"
        );
    }
}

#[test]
fn c019_without_tiles_left_offers_nothing() {
    let set = c019_set();
    let mut players = offline_players(0);
    let mut pending = None;
    let transition = dispatch_players(&set, 0, Space::Farmland, &mut players, &mut pending);
    assert!(
        !matches!(transition, Transition::Paused(_)),
        "an exhausted card must not pause"
    );
}

// ---------------- production path (real Game + pending resolution) ----------------

/// A committed game whose owner holds C019 with `tiles` on the card. The
/// starting farm holds only the two rooms, so the fixture seeds one bare field:
/// the adjacency rule then anchors a long, deterministic candidate list on the
/// cells around it.
fn game_with_c019(tiles: u32) -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, c019_set()).expect("card game");
    let owner = 0;
    // The dispatcher only offers the owner's plow when the owner is the actor,
    // and the dealt start player is seed-dependent.
    game.public.active_player = owner;
    // A real play moves the card from the hand/undealt partition into the
    // played area; pushing it without removing the original instance would
    // leave the card partition invalid for the committed `apply` path.
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "C019");
    }
    game.cards.undealt.retain(|id| id != "C019");
    let points = game
        .card_set
        .definition("C019")
        .expect("C019 is defined")
        .points;
    game.public.players[owner].card_points += points;
    game.public.players[owner]
        .played_cards
        .push("C019".to_string());
    game.public.players[owner]
        .card_field_tiles
        .insert("C019".to_string(), tiles);
    // The starting farm already holds two rooms; seed one bare field OUTSIDE
    // the room cluster so the adjacency anchor is unambiguous and the offered
    // list is deterministic.
    game.public.players[owner].farm[6].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.validate()
        .expect("the plow fixture is a legal position");
    game
}

/// A committed two-seat game with C019 in player 0's HAND, three occupations
/// already played and 3 wood in supply — i.e. a position where the printed
/// card is legal. Both the card and the occupation ids are real definitions in
/// the set and are moved (never duplicated) between zones, so the location
/// partition and `card_points` stay consistent with the definitions.
fn game_ready_to_play_c019() -> Game {
    let set = set_with_occupations();
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set).expect("card game");
    let owner = 0;
    // Pull C019 into the owner's hand from wherever the deal put it.
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "C019");
    }
    game.cards.undealt.retain(|id| id != "C019");
    game.cards.hands[owner].push("C019".to_string());
    // Three occupations already in play (their definitions are in the set).
    for id in ["O1", "O2", "O3"] {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|other| other != id);
        }
        game.cards.undealt.retain(|other| other != id);
        game.public.players[owner].played_cards.push(id.to_string());
        let points = game
            .card_set
            .definition(id)
            .expect("occupation definition")
            .points;
        game.public.players[owner].card_points += points;
    }
    game.public.players[owner].supply.wood = 3;
    // The starting farm holds only the two rooms, so every other cell is a
    // legal first field and the Farmland plow has something to offer.
    game.public.players[owner].farm[6].tile = Tile::Empty;
    game.public.active_player = owner;
    game
}

/// Play C019 through the REAL committed path: `Game::apply` on MeetingPlace
/// with `Detail::PlayMinor`. The Before phase must stack the printed tiles on
/// the card, and the card must end up in the played area (not the hand).
#[test]
fn c019_stacks_its_tiles_when_played_through_the_engine() {
    let mut game = game_ready_to_play_c019();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C019".into(),
        },
    })
    .expect("C019 must play through the production path");
    let p = &game.public.players[0];
    assert!(
        p.played_cards.iter().any(|id| id == "C019"),
        "the card moved to the played area"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == "C019"),
        "the card left the hand"
    );
    assert_eq!(p.supply.wood, 0, "the printed 3 wood is paid");
    assert_eq!(
        p.card_field_tiles.get("C019").copied(),
        Some(4),
        "the Before phase stacks the 4 printed field tiles"
    );
    game.validate()
        .expect("the committed state still validates");
}

/// The after-worker half through the REAL one-shot `Game::apply`: the optional
/// plow has a deterministic default (take the offered fields, like A018), so
/// `apply` must resolve it inside the same transaction and finish the action
/// instead of stranding an interrupt. The default must also charge the card
/// tiles: two fields plowed means two tiles gone.
#[test]
fn c019_plow_is_resolved_by_the_one_shot_apply() {
    let mut game = game_ready_to_play_c019();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C019".into(),
        },
    })
    .expect("C019 plays");
    assert_eq!(
        game.public.players[0].card_field_tiles.get("C019").copied(),
        Some(4),
        "the play stacked the printed tiles"
    );
    let before = fields(&game, 0);
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 6 },
    })
    .expect("the optional plow must resolve with its deterministic default");
    assert!(game.pending.is_none(), "no interrupt is left behind");
    assert_eq!(
        fields(&game, 0),
        before + 3,
        "one field from the Farmland action itself plus C019's two offered tiles"
    );
    assert_eq!(
        game.public.players[0].card_field_tiles.get("C019").copied(),
        Some(2),
        "two plowed fields consume exactly two card tiles"
    );
}

/// Run the real after-worker chain over the committed game's own state.
/// `dispatch_after_worker` is the exact dispatcher `apply` runs; only the
/// engine-level pause bookkeeping (decision id, `state_hash_before`, PostWork
/// continuation) is left to the caller, which is why `stamp_and_resolve`
/// exists below.
fn dispatch_game(game: &mut Game, space: Space) -> Transition {
    let actor = game.public.active_player;
    dispatch_after_worker(
        &game.card_set,
        actor,
        space,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.public.well_food_schedule,
        game.public.round,
        actor,
        &game.public.used,
        &game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
    )
    .expect("after-worker dispatch")
}

/// The engine's pause-commit stamps `state_hash_before`; a bare dispatcher
/// leaves it empty, so the test stamps it before resolving. Everything after
/// that (resolution, PostWork continuation, event log) is the real engine
/// code path.
fn stamp_and_resolve(game: &mut Game, resolution: PendingResolution) -> Transition {
    let hash = game.state_hash();
    if let Some(pending) = game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
    game.resolve_pending_and_resume(resolution)
        .expect("resolution must apply")
}

fn fields(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

/// The full plow decision on a committed game: `resolve_pending_and_resume`
/// applies the choice and finishes the action, and the card tile ledger is
/// charged exactly once per field actually plowed.
#[test]
fn c019_resolving_two_plows_consumes_two_card_tiles() {
    let mut game = game_with_c019(4);
    let before = fields(&game, 0);
    let transition = dispatch_game(&mut game, Space::Farmland);
    assert!(matches!(transition, Transition::Paused(_)));
    let sites = match &game.pending().expect("plow pending").kind {
        PendingKind::PlowFields { valid_sites, .. } => valid_sites.clone(),
        other => panic!("expected PlowFields, got {other:?}"),
    };
    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0, 1],
        },
    );
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
    assert_eq!(
        fields(&game, 0),
        before + 2,
        "exactly two fields are plowed"
    );
    for site in [sites[0], sites[1]] {
        assert!(
            matches!(game.public.players[0].farm[site].tile, Tile::Field { .. }),
            "the offered site {site} became a field"
        );
    }
    assert_eq!(
        game.public.players[0].card_field_tiles.get("C019").copied(),
        Some(2),
        "two plowed fields consume two card tiles"
    );
}

#[test]
fn c019_accepts_a_smaller_choice_than_the_maximum() {
    // "up to 2 more fields": one is a legal choice.
    let mut game = game_with_c019(4);
    dispatch_game(&mut game, Space::Farmland);
    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    );
    assert_eq!(transition, Transition::Completed);
    assert_eq!(
        game.public.players[0].card_field_tiles.get("C019").copied(),
        Some(3),
        "one plowed field consumes one card tile"
    );
}

#[test]
fn c019_declining_keeps_every_card_tile() {
    let mut game = game_with_c019(4);
    dispatch_game(&mut game, Space::Farmland);
    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: Vec::new(),
        },
    );
    assert_eq!(transition, Transition::Completed);
    assert_eq!(
        game.public.players[0].card_field_tiles.get("C019").copied(),
        Some(4),
        "declining plows nothing and spends no card tile"
    );
}
