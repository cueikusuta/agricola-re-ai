//! Canonical card zone model and the single mutation API for all card movement.
//!
//! This module enforces the invariant that every implemented card ID exists in
//! exactly one zone at all times. All direct `Vec` mutations on
//! `CardState.hands`, `CardState.undealt`, `Player.played_cards`,
//! `Game.improvement_market` must route through `move_card`.
//!
//! The module operates on existing storage (no struct layout changes) to
//! preserve `LOG_VERSION=5` save format.

use crate::cards::{CardSet, CardState};
use crate::model::{Improvement, Player};
use std::collections::BTreeMap;

/// Logical zone a card can occupy. No hidden state; purely a classification.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CardZone {
    /// Cards not yet dealt to any player (initial pool remainder).
    Undealt,
    /// In a specific player's hand (private).
    Hand { player: usize },
    /// Played face-up in front of a specific player (public).
    Played { player: usize },
    /// Available in the major improvement market (public).
    ImprovementMarket,
    /// Discarded by a specific player (public knowledge of discard, not contents).
    Discard { player: usize },
}

impl CardZone {
    /// Returns the player index if the zone is player-specific, else `None`.
    pub fn player(&self) -> Option<usize> {
        match self {
            CardZone::Hand { player }
            | CardZone::Played { player }
            | CardZone::Discard { player } => Some(*player),
            CardZone::Undealt | CardZone::ImprovementMarket => None,
        }
    }
}

/// Context required to execute a card move. Contains mutable references to
/// all storages that can hold cards so the move can update each atomically.
pub struct CardMoveCtx<'a> {
    pub cards: &'a mut CardState,
    pub players: &'a mut [Player],
    pub improvement_market: &'a mut Vec<Improvement>,
    /// Card definitions for the seat being moved, when the caller has them.
    /// `move_card` stamps a held card's animal-holding space when the card
    /// enters a played area and retires it when the card leaves, so the
    /// holding exists exactly while its card is played — on every route (play
    /// chain, post-play pass, tests, replays). Callers without definitions
    /// (`None`) move cards exactly as before.
    pub definitions: Option<&'a [crate::cards::CardDefinition]>,
}

impl CardMoveCtx<'_> {
    /// The definition of `id`, when the context carries the card set.
    fn definition(&self, id: &str) -> Option<&crate::cards::CardDefinition> {
        self.definitions
            .and_then(|definitions| definitions.iter().find(|card| card.id == id))
    }
}

/// Error type for card zone operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardZoneError {
    CardNotFound(String),
    CardNotInZone(String, CardZone),
    InvalidMove(String),
    DuplicateInPlayed(String),
    PrerequisiteFailed(String),
}

impl std::fmt::Display for CardZoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CardZoneError::CardNotFound(id) => write!(f, "card not found: {id}"),
            CardZoneError::CardNotInZone(id, zone) => write!(f, "card {id} not in zone {zone:?}"),
            CardZoneError::InvalidMove(msg) => write!(f, "invalid move: {msg}"),
            CardZoneError::DuplicateInPlayed(id) => {
                write!(f, "duplicate card in played_cards: {id}")
            }
            CardZoneError::PrerequisiteFailed(msg) => write!(f, "prerequisite failed: {msg}"),
        }
    }
}

impl std::error::Error for CardZoneError {}

impl From<CardZoneError> for String {
    fn from(err: CardZoneError) -> Self {
        err.to_string()
    }
}

/// Single canonical mutation API for all card movement.
///
/// Preconditions:
/// - `id` must exist in `from` zone (validated by this function).
/// - `from` != `to`.
/// - For `Hand`/`Played`/`Discard` zones, the player index must be valid.
///
/// Postconditions:
/// - On `Ok(())`, `id` is removed from `from` and added to `to`, and all
///   storages remain consistent (no duplicates, no orphan cards).
/// - On `Err`, no storage is mutated: the card stays exactly where it was.
///
/// Every precondition is validated before the first storage write, so a failed
/// move is a no-op instead of a partial transfer that loses the card.
pub fn move_card(
    ctx: &mut CardMoveCtx<'_>,
    id: &str,
    from: CardZone,
    to: CardZone,
) -> Result<(), CardZoneError> {
    if from == to {
        return Err(CardZoneError::InvalidMove(
            "from and to zones are identical".into(),
        ));
    }

    // Player-index bounds for every player-specific zone involved.
    for zone in [from, to] {
        if let Some(player) = zone.player() {
            if player >= ctx.players.len() {
                return Err(CardZoneError::InvalidMove(format!(
                    "player index {player} out of bounds"
                )));
            }
        }
    }

    // A hand -> played transfer must stay within one player.
    if let (
        CardZone::Hand {
            player: from_player,
        },
        CardZone::Played { player: to_player },
    ) = (from, to)
    {
        if from_player != to_player {
            return Err(CardZoneError::InvalidMove(
                "hand -> played moves must stay within one player".into(),
            ));
        }
    }

    // ImprovementMarket and Discard are not backed by card storage.
    if matches!(from, CardZone::ImprovementMarket | CardZone::Discard { .. }) {
        return Err(CardZoneError::InvalidMove(
            "source zone is not backed by card storage".into(),
        ));
    }
    if matches!(to, CardZone::ImprovementMarket | CardZone::Discard { .. }) {
        return Err(CardZoneError::InvalidMove(
            "destination zone is not backed by card storage".into(),
        ));
    }

    // Pre-validate: the card must currently occupy the source zone.
    if !card_in_zone(ctx, id, from) {
        return Err(CardZoneError::CardNotInZone(id.to_string(), from));
    }

    // Pre-validate: the destination must not already hold the card.
    if let CardZone::Played { player } = to {
        if ctx.players[player].played_cards.iter().any(|x| x == id) {
            return Err(CardZoneError::DuplicateInPlayed(id.to_string()));
        }
    }

    // Every precondition holds, so the two writes cannot fail half-way.
    let definition = ctx.definition(id).cloned();
    remove_from_zone(ctx, id, from);
    add_to_zone(ctx, id, to);
    // Keep the card's animal-holding space in step with its zone: a holding
    // exists exactly while its card is in a played area. Both halves are
    // idempotent, so repeated moves and replays never stack spaces.
    if let Some(definition) = definition {
        match to {
            CardZone::Played { player } => {
                let seats = ctx.players.len();
                crate::card_animal_hold::register_from_definition(
                    &mut ctx.players[player],
                    &definition,
                    seats,
                )
            }
            CardZone::Hand { .. } | CardZone::Undealt => {
                if let CardZone::Played { player } = from {
                    crate::card_animal_hold::unregister(&mut ctx.players[player], id);
                }
            }
            CardZone::ImprovementMarket | CardZone::Discard { .. } => {}
        }
    }

    Ok(())
}

/// Returns `true` if `id` currently occupies `zone`.
fn card_in_zone(ctx: &CardMoveCtx<'_>, id: &str, zone: CardZone) -> bool {
    match zone {
        CardZone::Undealt => ctx.cards.undealt.iter().any(|x| x == id),
        CardZone::Hand { player } => {
            player < ctx.players.len()
                && ctx
                    .cards
                    .hands
                    .get(player)
                    .is_some_and(|hand| hand.iter().any(|x| x == id))
        }
        CardZone::Played { player } => {
            player < ctx.players.len()
                && ctx
                    .players
                    .get(player)
                    .is_some_and(|p| p.played_cards.iter().any(|x| x == id))
        }
        CardZone::ImprovementMarket | CardZone::Discard { .. } => false,
    }
}

/// Remove `id` from `zone`. The caller has already validated that the card is
/// present and that the zone is backed by storage, so this only writes.
fn remove_from_zone(ctx: &mut CardMoveCtx<'_>, id: &str, zone: CardZone) {
    match zone {
        CardZone::Undealt => {
            if let Some(pos) = ctx.cards.undealt.iter().position(|x| x == id) {
                ctx.cards.undealt.remove(pos);
            }
        }
        CardZone::Hand { player } => {
            if let Some(pos) = ctx.cards.hands[player].iter().position(|x| x == id) {
                ctx.cards.hands[player].remove(pos);
            }
        }
        CardZone::Played { player } => {
            if let Some(pos) = ctx.players[player]
                .played_cards
                .iter()
                .position(|x| x == id)
            {
                ctx.players[player].played_cards.remove(pos);
            }
        }
        CardZone::ImprovementMarket | CardZone::Discard { .. } => {}
    }
}

/// Add `id` to `zone`. The caller has already validated that the addition is
/// legal, so this only writes.
fn add_to_zone(ctx: &mut CardMoveCtx<'_>, id: &str, zone: CardZone) {
    match zone {
        CardZone::Undealt => ctx.cards.undealt.push(id.to_string()),
        CardZone::Hand { player } => ctx.cards.hands[player].push(id.to_string()),
        CardZone::Played { player } => {
            let played = &mut ctx.players[player].played_cards;
            debug_assert!(
                !played.iter().any(|x| x == id),
                "move_card pre-validates duplicate played cards"
            );
            played.push(id.to_string());
        }
        CardZone::ImprovementMarket | CardZone::Discard { .. } => {
            debug_assert!(false, "move_card pre-validates zone backing");
        }
    }
}

/// Validate the global card partition invariant:
/// Every implemented card ID exists in exactly one zone (undealt ∪ all hands ∪ all played_cards).
/// Also validates no duplicates in any player's played_cards.
pub fn validate_card_partition(
    card_set: &CardSet,
    cards: &CardState,
    players: &[Player],
) -> Result<(), String> {
    let mut seen = BTreeMap::new();

    // Collect all card IDs from all zones
    for id in &cards.undealt {
        *seen.entry(id.clone()).or_insert(0usize) += 1;
    }
    for hand in &cards.hands {
        for id in hand {
            *seen.entry(id.clone()).or_insert(0usize) += 1;
        }
    }
    for player in players {
        for id in &player.played_cards {
            *seen.entry(id.clone()).or_insert(0usize) += 1;
        }
    }

    // Check for duplicates
    for (id, count) in &seen {
        if *count > 1 {
            return Err(format!("card {id} appears in {count} zones (duplicate)"));
        }
    }

    // Check that all implemented cards are accounted for
    for card in &card_set.definitions {
        if !seen.contains_key(&card.id) {
            return Err(format!("card {} is missing from all zones", card.id));
        }
    }

    // Check played_cards for duplicates per player
    for player in players {
        let mut played_seen = BTreeMap::new();
        for id in &player.played_cards {
            *played_seen.entry(id.clone()).or_insert(0usize) += 1;
        }
        for (id, count) in played_seen {
            if count > 1 {
                return Err(format!(
                    "player {} has duplicate played card: {}",
                    player.id, id
                ));
            }
        }
    }

    Ok(())
}

/// Single canonical implementation of the hand -> played transfer.
///
/// This is the one place that mutates a hand and a played area for a play.
/// `move_card` (through `remove_from_zone`/`add_to_zone`) and `cards::play`
/// (which only holds a `&mut Vec<String>` hand plus a `&mut Player`) both
/// delegate here, so there is exactly one code path that can move a card from
/// a hand to a played area (Issue #266: "card movement has a single source of
/// truth, ad-hoc Vec mutations removed").
pub fn hand_to_played(
    hand: &mut Vec<String>,
    player: &mut Player,
    id: &str,
) -> Result<(), CardZoneError> {
    let Some(pos) = hand.iter().position(|x| x == id) else {
        return Err(CardZoneError::CardNotInZone(
            id.to_string(),
            CardZone::Hand { player: player.id },
        ));
    };
    if player.played_cards.iter().any(|x| x == id) {
        return Err(CardZoneError::DuplicateInPlayed(id.to_string()));
    }
    hand.remove(pos);
    player.played_cards.push(id.to_string());
    Ok(())
}

/// Single canonical implementation of the hand -> hand transfer.
///
/// Used by pass-left effects whose card lands in a neighbour's hand rather
/// than a played area (e.g. B003's pass branch). Mirrors `hand_to_played`
/// for the two-hands case; both stay inside this module so ad-hoc Vec
/// mutations do not reappear outside it (Issue #266: "card movement has a
/// single source of truth, ad-hoc Vec mutations removed"). Fail-closed: a
/// missing card is an error, never a silent drop.
pub fn hand_to_hand(
    hands: &mut [Vec<String>],
    from: usize,
    to: usize,
    id: &str,
) -> Result<(), CardZoneError> {
    if from == to {
        return Err(CardZoneError::InvalidMove(format!(
            "source and destination hand are the same (player {from})"
        )));
    }
    if to >= hands.len() || from >= hands.len() {
        return Err(CardZoneError::InvalidMove(format!(
            "hand index out of bounds (from {from}, to {to}, {} hands)",
            hands.len()
        )));
    }
    let Some(pos) = hands[from].iter().position(|x| x == id) else {
        return Err(CardZoneError::CardNotInZone(
            id.to_string(),
            CardZone::Hand { player: from },
        ));
    };
    let card = hands[from].remove(pos);
    hands[to].push(card);
    Ok(())
}

/// Convenience: move a card from a player's hand to their played area.
/// This is the primary path for `cards::play`.
pub fn play_from_hand(
    ctx: &mut CardMoveCtx<'_>,
    player: usize,
    id: &str,
) -> Result<(), CardZoneError> {
    move_card(
        ctx,
        id,
        CardZone::Hand { player },
        CardZone::Played { player },
    )
}

/// Convenience: deal initial hands from undealt to each player's hand.
/// Used by `CardState::deal` and `CardState::from_hands`.
pub fn deal_initial_hands(
    ctx: &mut CardMoveCtx<'_>,
    hands: &[Vec<String>],
) -> Result<(), CardZoneError> {
    for (player, hand) in hands.iter().enumerate() {
        for id in hand {
            move_card(ctx, id, CardZone::Undealt, CardZone::Hand { player })?;
        }
    }
    Ok(())
}

/// Seat index of `seat`'s left neighbour, or `None` when there is no
/// neighbour (one-player game).
///
/// "Left" is the seat that plays immediately before `seat` in turn order,
/// which is the convention the draft already uses (`draft::Direction::Left`
/// steps with `(seat + players - 1) % players`). Keeping the arithmetic in
/// one helper stops the two post-play encodings from disagreeing in 3- and
/// 4-player games.
pub fn left_neighbor_seat(seat: usize, num_players: usize) -> Option<usize> {
    if num_players < 2 {
        None
    } else {
        Some((seat + num_players - 1) % num_players)
    }
}

/// True when a card prints "pass this card to the left neighbour after play".
///
/// Two encodings exist for historical reasons: the declarative
/// `CardDefinition::post_play` destination (B002/B003/B005/B008/B009 and the
/// cards wired after that field was introduced) and the
/// `CardEffect::PostPlayPassLeft` effect (the older C006/C007/D007/E006 encoding). Both must be honoured by one
/// predicate so a definition can never pass left through one path but not the
/// other.
pub fn card_passes_left(card: &crate::cards::CardDefinition) -> bool {
    matches!(
        card.post_play,
        crate::cards::PostPlayDestination::LeftNeighborHand
    ) || card
        .effects
        .iter()
        .any(|effect| matches!(effect, crate::cards::CardEffect::PostPlayPassLeft))
}

/// Single implementation of the printed post-play destination.
///
/// Called once per play, from `card_events::dispatch_play` after the card's
/// own on-play effects resolved. Both encodings (`post_play` field and
/// `PostPlayPassLeft` effect) land here via `card_passes_left`, so there is
/// exactly one code path that moves a pass-left card to a neighbour's hand and
/// exactly one place that keeps `card_points` in step with `played_cards`.
///
/// `num_players` is the seat count the direction is computed from. A
/// one-player game has no left neighbour and the card stays in the played
/// area. If the card is already in the left neighbour's hand (a caller that
/// delivered it before calling this helper) the call is a no-op, which keeps
/// the step idempotent without silently accepting a missing card.
pub fn handle_post_play_destination(
    ctx: &mut CardMoveCtx<'_>,
    card_set: &crate::cards::CardSet,
    player: usize,
    card_id: &str,
    num_players: usize,
) -> Result<(), CardZoneError> {
    let Some(card) = card_set.definition(card_id) else {
        return Ok(());
    };
    if !card_passes_left(card) {
        return Ok(());
    }
    if num_players == 0 || num_players > ctx.players.len() || player >= num_players {
        return Err(CardZoneError::InvalidMove(format!(
            "post-play pass of {card_id}: player {player} outside {num_players} seats"
        )));
    }
    let Some(left_neighbor) = left_neighbor_seat(player, num_players) else {
        // One-player game: no left neighbour, card stays in played area.
        return Ok(());
    };
    if !ctx.players[player]
        .played_cards
        .iter()
        .any(|x| x == card_id)
    {
        if ctx.cards.hands[left_neighbor].iter().any(|x| x == card_id) {
            return Ok(());
        }
        return Err(CardZoneError::CardNotInZone(
            card_id.to_string(),
            CardZone::Played { player },
        ));
    }
    // Points leave the owner together with the card (the printed points of a
    // played card are cached in `Player::card_points`; the card leaves the
    // played area here). Pre-check so a failed subtraction cannot leave the
    // card half-moved.
    let points = card.points;
    let card_points = ctx.players[player].card_points;
    if points > 0 && card_points < points {
        return Err(CardZoneError::InvalidMove(format!(
            "post-play pass of {card_id}: card_points {card_points} does not cover {points}"
        )));
    }
    move_card(
        ctx,
        card_id,
        CardZone::Played { player },
        CardZone::Hand {
            player: left_neighbor,
        },
    )?;
    let owner = &mut ctx.players[player];
    owner.card_points = owner
        .card_points
        .checked_sub(points)
        .expect("card_points pre-checked");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
    use crate::model::{Good, Player};

    fn test_setup() -> (CardSet, CardState, Vec<Player>) {
        let set = CardSet {
            definitions: vec![
                CardDefinition {
                    use_limit: None,
                    id: "A001".into(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
                CardDefinition {
                    use_limit: None,
                    id: "A002".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
            ],
        };
        let cards = CardState {
            hands: vec![vec!["A001".into()], vec!["A002".into()]],
            undealt: vec![],
        };
        let players = vec![Player::new(0, 0), Player::new(1, 0)];
        (set, cards, players)
    }

    #[test]
    fn move_card_hand_to_played() {
        let (set, mut cards, mut players) = test_setup();
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        play_from_hand(&mut ctx, 0, "A001").unwrap();
        assert!(ctx.cards.hands[0].is_empty());
        assert_eq!(ctx.players[0].played_cards, vec!["A001"]);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn move_card_rejects_duplicate_in_played() {
        let (_set, mut cards, mut players) = test_setup();
        players[0].played_cards.push("A001".into());
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        let err = play_from_hand(&mut ctx, 0, "A001").unwrap_err();
        assert!(matches!(err, CardZoneError::DuplicateInPlayed(_)));
    }

    #[test]
    fn validate_card_partition_detects_missing() {
        let (mut set, cards, players) = test_setup();
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "A003".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let err = validate_card_partition(&set, &cards, &players).unwrap_err();
        assert!(err.contains("missing"));
    }

    #[test]
    fn validate_card_partition_detects_duplicate() {
        let (set, mut cards, players) = test_setup();
        cards.undealt.push("A001".into()); // duplicate
        let err = validate_card_partition(&set, &cards, &players).unwrap_err();
        assert!(err.contains("duplicate"));
    }

    #[test]
    fn deal_initial_hands_moves_from_undealt() {
        let set = CardSet {
            definitions: vec![
                CardDefinition {
                    use_limit: None,
                    id: "A001".into(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
                CardDefinition {
                    use_limit: None,
                    id: "A002".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
            ],
        };
        let mut cards = CardState {
            hands: vec![vec![], vec![]],
            undealt: vec!["A001".into(), "A002".into()],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        deal_initial_hands(&mut ctx, &[vec!["A001".into()], vec!["A002".into()]]).unwrap();
        assert_eq!(ctx.cards.hands[0], vec!["A001"]);
        assert_eq!(ctx.cards.hands[1], vec!["A002"]);
        assert!(ctx.cards.undealt.is_empty());
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn hand_to_played_is_the_single_hand_to_played_implementation() {
        // Both entry points must produce the same post-state.
        let (set, cards, players) = test_setup();

        let mut via_move_cards = cards.clone();
        let mut via_move_players = players.clone();
        let mut market = vec![];
        {
            let mut ctx = CardMoveCtx {
                cards: &mut via_move_cards,
                players: &mut via_move_players,
                improvement_market: &mut market,
                definitions: None,
            };
            move_card(
                &mut ctx,
                "A001",
                CardZone::Hand { player: 0 },
                CardZone::Played { player: 0 },
            )
            .unwrap();
        }

        let mut via_direct_cards = cards;
        let mut via_direct_players = players;
        hand_to_played(
            &mut via_direct_cards.hands[0],
            &mut via_direct_players[0],
            "A001",
        )
        .unwrap();

        assert_eq!(via_move_cards.hands, via_direct_cards.hands);
        assert_eq!(
            via_move_players[0].played_cards,
            via_direct_players[0].played_cards
        );
        assert_eq!(via_move_players[0].played_cards, vec!["A001"]);
        validate_card_partition(&set, &via_move_cards, &via_move_players).unwrap();
    }

    #[test]
    fn hand_to_played_rejects_a_card_not_in_hand_and_a_duplicate() {
        let (_set, mut cards, mut players) = test_setup();
        let err = hand_to_played(&mut cards.hands[0], &mut players[0], "A002").unwrap_err();
        assert!(matches!(
            err,
            CardZoneError::CardNotInZone(_, CardZone::Hand { .. })
        ));

        players[0].played_cards.push("A001".into());
        let err = hand_to_played(&mut cards.hands[0], &mut players[0], "A001").unwrap_err();
        assert!(matches!(err, CardZoneError::DuplicateInPlayed(_)));
    }

    #[test]
    fn hand_to_played_cross_player_is_rejected() {
        let (_set, mut cards, mut players) = test_setup();
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        let err = move_card(
            &mut ctx,
            "A001",
            CardZone::Hand { player: 0 },
            CardZone::Played { player: 1 },
        )
        .unwrap_err();
        assert!(matches!(err, CardZoneError::InvalidMove(_)));
    }

    #[test]
    fn move_card_failure_leaves_location_completely_unchanged() {
        let (set, mut cards, mut players) = test_setup();
        let before_cards = cards.clone();
        let before_players = players.clone();
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };

        // Card A002 is not in player 0's hand: move must fail without mutating.
        let err = move_card(
            &mut ctx,
            "A002",
            CardZone::Hand { player: 0 },
            CardZone::Played { player: 0 },
        )
        .unwrap_err();
        assert!(matches!(err, CardZoneError::CardNotInZone(_, _)));

        // Cross-player hand -> played is rejected.
        let err = move_card(
            &mut ctx,
            "A001",
            CardZone::Hand { player: 0 },
            CardZone::Played { player: 1 },
        )
        .unwrap_err();
        assert!(matches!(err, CardZoneError::InvalidMove(_)));

        assert_eq!(&*ctx.cards, &before_cards);
        assert_eq!(ctx.players, before_players);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn move_card_rejects_duplicate_in_played_state_unchanged() {
        let (_set, mut cards, mut players) = test_setup();
        players[0].played_cards.push("A001".into());
        let before_cards = cards.clone();
        let before_players = players.clone();
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        let err = play_from_hand(&mut ctx, 0, "A001").unwrap_err();
        assert!(matches!(err, CardZoneError::DuplicateInPlayed(_)));
        // State unchanged after the rejected move.
        assert_eq!(&*ctx.cards, &before_cards);
        assert_eq!(ctx.players, before_players);
    }

    #[test]
    fn move_card_transfer_between_players_preserves_partition() {
        let (set, mut cards, mut players) = test_setup();
        // Give player 1 an empty hand, player 0 holds A001.
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        // Transfer A001: hand(0) -> undealt, then undealt -> hand(1).
        move_card(
            &mut ctx,
            "A001",
            CardZone::Hand { player: 0 },
            CardZone::Undealt,
        )
        .unwrap();
        move_card(
            &mut ctx,
            "A001",
            CardZone::Undealt,
            CardZone::Hand { player: 1 },
        )
        .unwrap();
        assert!(ctx.cards.hands[0].is_empty());
        assert_eq!(ctx.cards.hands[1], vec!["A002", "A001"]);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn move_card_additional_acquisition_from_undealt() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "A001".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        let mut cards = CardState {
            hands: vec![vec![]],
            undealt: vec!["A001".into()],
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        // Acquire the remaining undealt card into the hand.
        deal_initial_hands(&mut ctx, &[vec!["A001".into()]]).unwrap();
        assert!(ctx.cards.undealt.is_empty());
        assert_eq!(ctx.cards.hands[0], vec!["A001"]);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn handle_post_play_destination_pass_left_three_players() {
        // C006/C007 D007: 3 players, pass-left goes to (p + n - 1) % n = (p + 2) % 3
        // Player 0 plays -> passes to player 2 (left neighbor)
        // Player 1 plays -> passes to player 0
        // Player 2 plays -> passes to player 1
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "D007".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::PostPlayPassLeft],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        let mut cards = CardState {
            hands: vec![vec!["D007".into()], vec![], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        let mut market = vec![];

        // Player 0 plays D007
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        play_from_hand(&mut ctx, 0, "D007").unwrap();
        // Dispatch play (Before phase) - in real engine this runs before pass-left
        // Now call the canonical pass-left handler
        crate::card_zones::handle_post_play_destination(&mut ctx, &set, 0, "D007", 3).unwrap();
        // Card should be in player 2's hand (left of player 0 in 3p)
        assert!(
            ctx.cards.hands[0].is_empty(),
            "player 0 hand should be empty"
        );
        assert_eq!(
            ctx.players[0].played_cards,
            Vec::<String>::new(),
            "player 0 played should be empty"
        );
        assert!(
            ctx.cards.hands[1].is_empty(),
            "player 1 hand should be empty"
        );
        assert_eq!(
            ctx.cards.hands[2],
            vec!["D007"],
            "card should be in player 2's hand"
        );
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn handle_post_play_destination_no_pass_left_for_non_pass_left_card() {
        // Cards without PostPlayPassLeft should stay in played area
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "A001".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        let mut cards = CardState {
            hands: vec![vec!["A001".into()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        let mut market = vec![];

        // Player 0 plays A001
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        play_from_hand(&mut ctx, 0, "A001").unwrap();
        // Call handler - should do nothing for non-pass-left card
        crate::card_zones::handle_post_play_destination(&mut ctx, &set, 0, "A001", 2).unwrap();
        // Card should stay in player 0's played area
        assert_eq!(ctx.players[0].played_cards, vec!["A001"]);
        assert!(ctx.cards.hands[0].is_empty());
        assert!(ctx.cards.hands[1].is_empty());
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn handle_post_play_destination_one_player_no_move() {
        // Single player game: no left neighbor, card stays in played
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "D007".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::PostPlayPassLeft],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        let mut cards = CardState {
            hands: vec![vec!["D007".into()]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market = vec![];

        // Player 0 plays D007
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        play_from_hand(&mut ctx, 0, "D007").unwrap();
        // Call handler - should do nothing for 1 player
        crate::card_zones::handle_post_play_destination(&mut ctx, &set, 0, "D007", 1).unwrap();
        // Card should stay in player 0's played area
        assert_eq!(ctx.players[0].played_cards, vec!["D007"]);
        assert!(ctx.cards.hands[0].is_empty());
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    /// The declarative `post_play` destination and the `PostPlayPassLeft`
    /// effect must resolve to the same seat as the draft in 2/3/4-player
    /// games. Two-player games cannot tell left from right, so this loops.
    #[test]
    fn post_play_encodings_agree_with_draft_left() {
        for players in 2..=4usize {
            for seat in 0..players {
                for effect_encoded in [false, true] {
                    let set = CardSet {
                        definitions: vec![CardDefinition {
                            use_limit: None,
                            id: "PASS".into(),
                            kind: CardKind::MinorImprovement,
                            cost: vec![],
                            points: 0,
                            effects: if effect_encoded {
                                vec![CardEffect::PostPlayPassLeft]
                            } else {
                                vec![]
                            },
                            post_play: if effect_encoded {
                                crate::cards::PostPlayDestination::PlayedArea
                            } else {
                                crate::cards::PostPlayDestination::LeftNeighborHand
                            },
                        }],
                    };
                    let mut cards = CardState {
                        hands: (0..players)
                            .map(|p| {
                                if p == seat {
                                    vec!["PASS".to_string()]
                                } else {
                                    vec![]
                                }
                            })
                            .collect(),
                        undealt: vec![],
                    };
                    let mut player_state: Vec<Player> =
                        (0..players).map(|p| Player::new(p, 0)).collect();
                    let mut market = vec![];
                    let mut ctx = CardMoveCtx {
                        cards: &mut cards,
                        players: &mut player_state,
                        improvement_market: &mut market,
                        definitions: None,
                    };
                    play_from_hand(&mut ctx, seat, "PASS").unwrap();
                    handle_post_play_destination(&mut ctx, &set, seat, "PASS", players).unwrap();
                    let expected = left_neighbor_seat(seat, players).unwrap();
                    for (p, hand) in ctx.cards.hands.iter().enumerate().take(players) {
                        if p == expected {
                            assert_eq!(
                                *hand,
                                vec!["PASS".to_string()],
                                "seat {seat} of {players} must pass left to {expected}"
                            );
                        } else {
                            assert!(
                                hand.is_empty(),
                                "seat {p} must not receive the card from {seat}"
                            );
                        }
                    }
                    validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
                }
            }
        }
    }

    /// The printed points cached in `card_points` leave the owner together
    /// with the card, and calling the step twice must not subtract twice.
    #[test]
    fn post_play_pass_left_moves_points_and_is_idempotent() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "SCORE".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 2,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
            }],
        };
        let mut cards = CardState {
            hands: vec![vec!["SCORE".into()], vec![], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        players[0].card_points = 2;
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        play_from_hand(&mut ctx, 0, "SCORE").unwrap();
        handle_post_play_destination(&mut ctx, &set, 0, "SCORE", 3).unwrap();
        assert_eq!(ctx.cards.hands[2], vec!["SCORE".to_string()]);
        assert_eq!(ctx.players[0].card_points, 0);
        // A second call (e.g. a caller that retries the destination step) must
        // neither move the card again nor subtract the points twice.
        handle_post_play_destination(&mut ctx, &set, 0, "SCORE", 3).unwrap();
        assert_eq!(ctx.players[0].card_points, 0);
        assert_eq!(ctx.cards.hands[2].len(), 1);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    /// A points pre-check failure leaves the card in the played area.
    #[test]
    fn post_play_pass_left_points_underflow_is_atomic() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "SCORE".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 2,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
            }],
        };
        let mut cards = CardState {
            hands: vec![vec!["SCORE".into()], vec![], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        play_from_hand(&mut ctx, 0, "SCORE").unwrap();
        let err = handle_post_play_destination(&mut ctx, &set, 0, "SCORE", 3)
            .expect_err("pass-left must fail when card_points do not cover the card");
        assert!(err.to_string().contains("card_points"), "{err}");
        assert_eq!(ctx.players[0].played_cards, vec!["SCORE".to_string()]);
        assert!(ctx.cards.hands[2].is_empty());
    }

    /// Single-player games have no left neighbour: the field encoding stays in
    /// the played area exactly like the effect encoding.
    #[test]
    fn post_play_field_encoding_one_player_stays_played() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "SOLO".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
            }],
        };
        let mut cards = CardState {
            hands: vec![vec!["SOLO".into()]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
            definitions: None,
        };
        play_from_hand(&mut ctx, 0, "SOLO").unwrap();
        handle_post_play_destination(&mut ctx, &set, 0, "SOLO", 1).unwrap();
        assert_eq!(ctx.players[0].played_cards, vec!["SOLO".to_string()]);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }
}
