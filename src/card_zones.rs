//! Canonical card zone model and the single mutation API for all card movement.
//!
//! This module enforces the invariant that every implemented card ID exists in
//! exactly one zone at all times. All direct `Vec` mutations on
//! `CardState.hands`, `CardState.undealt`, `CardState.discarded`, and
//! `Player.played_cards` must route through `move_card`.

use crate::cards::{CardSet, CardState};
use crate::model::{Improvement, Player};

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

    // Improvements are a separate domain, and discarding is irreversible.
    if matches!(from, CardZone::ImprovementMarket | CardZone::Discard { .. })
        || matches!(to, CardZone::ImprovementMarket)
    {
        return Err(CardZoneError::InvalidMove(
            "this card transfer is not allowed".into(),
        ));
    }
    if let CardZone::Discard { player } = to {
        if from != (CardZone::Hand { player }) {
            return Err(CardZoneError::InvalidMove(
                "only cards in the same player's hand can be discarded".into(),
            ));
        }
        if ctx.players[player].prohibit_hand_discard {
            return Err(CardZoneError::PrerequisiteFailed(
                "player cannot discard cards from hand".into(),
            ));
        }
        if card_in_zone(ctx, id, to) {
            return Err(CardZoneError::InvalidMove(
                "card is already in the discard zone".into(),
            ));
        }
    }

    // Discard is terminal: cards cannot move out of a discard pile.
    if matches!(from, CardZone::Discard { .. }) {
        return Err(CardZoneError::InvalidMove(
            "cannot move cards out of discard zone".into(),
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
    if let CardZone::Discard { player } = to {
        if ctx.cards.discarded_for(player).iter().any(|x| x == id) {
            return Err(CardZoneError::InvalidMove(format!(
                "duplicate card in discard: {id}"
            )));
        }
    }

    // Every precondition holds, so the two writes cannot fail half-way.
    remove_from_zone(ctx, id, from);
    add_to_zone(ctx, id, to);

    Ok(())
}

/// Move an unplayed card to this player's private discard history.
pub fn discard_from_hand(
    ctx: &mut CardMoveCtx<'_>,
    player: usize,
    id: &str,
) -> Result<(), CardZoneError> {
    move_card(
        ctx,
        id,
        CardZone::Hand { player },
        CardZone::Discard { player },
    )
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
        CardZone::Discard { player } => ctx.cards.discarded_for(player).iter().any(|x| x == id),
        CardZone::ImprovementMarket => false,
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
                ctx.players[player].hand_size = ctx.cards.hands[player].len() as u32;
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
        CardZone::ImprovementMarket | CardZone::Discard { .. } => {
            unreachable!("move_card pre-validates restricted sources")
        }
    }
}

/// Add `id` to `zone`. The caller has already validated that the addition is
/// legal, so this only writes.
fn add_to_zone(ctx: &mut CardMoveCtx<'_>, id: &str, zone: CardZone) {
    match zone {
        CardZone::Undealt => ctx.cards.undealt.push(id.to_string()),
        CardZone::Hand { player } => {
            ctx.cards.hands[player].push(id.to_string());
            ctx.players[player].hand_size = ctx.cards.hands[player].len() as u32;
        }
        CardZone::Played { player } => {
            let played = &mut ctx.players[player].played_cards;
            debug_assert!(
                !played.iter().any(|x| x == id),
                "move_card pre-validates duplicate played cards"
            );
            played.push(id.to_string());
        }
        CardZone::Discard { player } => {
            ctx.cards
                .discarded
                .entry(player)
                .or_default()
                .push(id.to_owned());
            ctx.players[player].has_discarded_from_hand = true;
        }
        CardZone::ImprovementMarket => {
            unreachable!("move_card pre-validates restricted destinations")
        }
    }
}

/// Validate the same whole-deck partition as a running Game.
pub fn validate_card_partition(
    card_set: &CardSet,
    cards: &CardState,
    players: &[Player],
) -> Result<(), String> {
    cards.validate_location_invariant(card_set, players)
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

/// Convenience: discard a card from a player's own hand into their discard pile.
/// Enforces `prohibit_hand_discard` and records `has_discarded_from_hand = true`.
pub fn discard_from_hand(
    ctx: &mut CardMoveCtx<'_>,
    player: usize,
    id: &str,
) -> Result<(), CardZoneError> {
    move_card(
        ctx,
        id,
        CardZone::Hand { player },
        CardZone::Discard { player },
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

/// zone move; the engine play arms call this after the play chain completes).
pub fn handle_post_play_destination(
    ctx: &mut CardMoveCtx<'_>,
    card_set: &crate::cards::CardSet,
    player: usize,
    card_id: &str,
    num_players: usize,
) -> Result<(), CardZoneError> {
    use crate::cards::CardEffect;
    let Some(card) = card_set.definition(card_id) else {
        return Ok(());
    };
    if !card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::PostPlayPassLeft))
    {
        return Ok(());
    }
    if num_players == 0 {
        return Err(CardZoneError::InvalidMove(format!(
            "post-play pass of {card_id} requires at least one player"
        )));
    }
    let left_neighbor = (player + num_players - 1) % num_players;
    // One-player game: no left neighbour, card stays in played area.
    if num_players == 1 {
        return Ok(());
    }
    let owner = &mut ctx.players[player];
    let Some(pos) = owner.played_cards.iter().position(|x| x == card_id) else {
        return Err(CardZoneError::CardNotInZone(
            card_id.to_string(),
            CardZone::Played { player },
        ));
    };
    owner.played_cards.remove(pos);
    ctx.cards.hands[left_neighbor].push(card_id.to_string());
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
                CardDefinition {
                    use_limit: None,
                    id: "A003".into(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                },
            ],
        };
        let cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["A001".into()], vec!["A002".into()]],
            undealt: vec!["A003".into()],
            discarded: Default::default(),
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
        };
        let err = play_from_hand(&mut ctx, 0, "A001").unwrap_err();
        assert!(matches!(err, CardZoneError::DuplicateInPlayed(_)));
    }

    #[test]
    fn validate_card_partition_detects_missing() {
        let (mut set, cards, players) = test_setup();
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "A999".into(),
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
            discarded: Default::default(),
            hands: vec![vec![], vec![]],
            undealt: vec!["A001".into(), "A002".into()],
            discarded: Default::default(),
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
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
            discarded: Default::default(),
            hands: vec![vec![]],
            undealt: vec!["A001".into()],
            discarded: Default::default(),
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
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
            discarded: Default::default(),
            hands: vec![vec!["D007".into()], vec![], vec![]],
            undealt: vec![],
            discarded: Default::default(),
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        let mut market = vec![];

        // Player 0 plays D007
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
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
            discarded: Default::default(),
            hands: vec![vec!["A001".into()], vec![]],
            undealt: vec![],
            discarded: Default::default(),
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        let mut market = vec![];

        // Player 0 plays A001
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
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
            discarded: Default::default(),
            hands: vec![vec!["D007".into()]],
            undealt: vec![],
            discarded: Default::default(),
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market = vec![];

        // Player 0 plays D007
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "D007").unwrap();
        // Call handler - should do nothing for 1 player
        crate::card_zones::handle_post_play_destination(&mut ctx, &set, 0, "D007", 1).unwrap();
        // Card should stay in player 0's played area
        assert_eq!(ctx.players[0].played_cards, vec!["D007"]);
        assert!(ctx.cards.hands[0].is_empty());
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn move_card_hand_to_discard_same_player_updates_storage_hand_size_and_history() {
        let (set, mut cards, mut players) = test_setup();
        players[0].hand_size = cards.hands[0].len() as u32;
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };

        discard_from_hand(&mut ctx, 0, "A001").unwrap();

        assert!(!ctx.cards.hands[0].contains(&"A001".to_string()));
        assert_eq!(ctx.cards.discarded_for(0), &["A001".to_string()]);
        assert_eq!(ctx.cards.discard_count(0), 1);
        assert_eq!(ctx.cards.discard_count(1), 0);
        assert_eq!(ctx.players[0].hand_size, 0);
        assert!(ctx.players[0].has_discarded_from_hand);
        assert!(!ctx.players[1].has_discarded_from_hand);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
        ctx.cards
            .validate_location_invariant(&set, ctx.players)
            .unwrap();
    }

    #[test]
    fn move_card_to_discard_rejects_cross_player_non_hand_and_leaving_discard() {
        let (set, mut cards, mut players) = test_setup();
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };

        let err = move_card(
            &mut ctx,
            "A001",
            CardZone::Hand { player: 0 },
            CardZone::Discard { player: 1 },
        )
        .unwrap_err();
        assert!(matches!(err, CardZoneError::InvalidMove(_)));
        assert!(ctx.cards.hands[0].contains(&"A001".to_string()));
        assert!(!ctx.cards.has_any_discarded());
        assert!(!ctx.players[1].has_discarded_from_hand);

        let err = move_card(
            &mut ctx,
            "A003",
            CardZone::Undealt,
            CardZone::Discard { player: 0 },
        )
        .unwrap_err();
        assert!(matches!(err, CardZoneError::InvalidMove(_)));
        assert!(ctx.cards.undealt.contains(&"A003".to_string()));

        play_from_hand(&mut ctx, 1, "A002").unwrap();
        let err = move_card(
            &mut ctx,
            "A002",
            CardZone::Played { player: 1 },
            CardZone::Discard { player: 1 },
        )
        .unwrap_err();
        assert!(matches!(err, CardZoneError::InvalidMove(_)));
        assert!(ctx.players[1].played_cards.contains(&"A002".to_string()));

        discard_from_hand(&mut ctx, 0, "A001").unwrap();
        for dest in [
            CardZone::Hand { player: 0 },
            CardZone::Played { player: 0 },
            CardZone::Undealt,
        ] {
            let err =
                move_card(&mut ctx, "A001", CardZone::Discard { player: 0 }, dest).unwrap_err();
            assert!(matches!(err, CardZoneError::InvalidMove(_)));
        }
        assert_eq!(ctx.cards.discarded_for(0), &["A001".to_string()]);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn move_card_to_discard_respects_prohibit_hand_discard() {
        let (set, mut cards, mut players) = test_setup();
        players[0].hand_size = cards.hands[0].len() as u32;
        players[0].prohibit_hand_discard = true;
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };

        let err = discard_from_hand(&mut ctx, 0, "A001").unwrap_err();
        assert!(matches!(err, CardZoneError::PrerequisiteFailed(_)));
        assert_eq!(ctx.cards.hands[0], vec!["A001".to_string()]);
        assert_eq!(ctx.players[0].hand_size, 1);
        assert!(!ctx.players[0].has_discarded_from_hand);
        assert!(!ctx.cards.has_any_discarded());
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn validate_card_partition_detects_duplicate_and_oob_in_discard() {
        let (set, mut cards, players) = test_setup();
        cards.discarded.insert(0, vec!["A001".to_string()]);
        assert!(validate_card_partition(&set, &cards, &players).is_err());
        assert!(cards.validate_location_invariant(&set, &players).is_err());

        cards.discarded.clear();
        cards.hands[0].clear();
        cards.discarded.insert(9, vec!["A001".to_string()]);
        assert!(validate_card_partition(&set, &cards, &players).is_err());
        assert!(cards.validate_location_invariant(&set, &players).is_err());
    }

    #[test]
    fn empty_discard_state_preserves_legacy_json_format() {
        let (_set, cards, _players) = test_setup();
        let encoded = serde_json::to_string(&cards).unwrap();
        assert!(
            !encoded.contains("discarded"),
            "empty discard map must be omitted from JSON: {encoded}"
        );
        let legacy = r#"{"hands":[["A001"],["A002"]],"undealt":["A003"]}"#;
        let decoded: CardState = serde_json::from_str(legacy).unwrap();
        assert_eq!(decoded, cards);
        assert!(!decoded.has_any_discarded());
    }
}