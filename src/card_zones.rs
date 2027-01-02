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

/// Same zone move, and also record the round the card was played in on
/// [`Player::played_card_rounds`] when the card's effects open a window on
/// the round after play (E140 荷馬車の運転手 / Carter reads that entry to
/// recognise its "next round" window). Every path that puts such a card into
/// the played area goes through here: the engine play arms and the pending
/// granted-action resolvers. Cards without such an effect keep the ledger
/// untouched, so exact `PublicState` comparisons (e.g.
/// `tests/e029_heirloom.rs`) still see identical states. The plain
/// [`play_from_hand`] stays for callers with no game context (zone-unit
/// tests, drafts), where no round exists.
pub fn play_from_hand_in_round(
    ctx: &mut CardMoveCtx<'_>,
    player: usize,
    id: &str,
    round: u8,
) -> Result<(), CardZoneError> {
    play_from_hand(ctx, player, id)?;
    if id == "D075" {
        crate::card_field::register_card_field(
            &mut ctx.players[player],
            crate::card_field::CardFieldSpec::wood_like_grain(id, 1, 2),
        )
        .map_err(CardZoneError::InvalidMove)?;
    }
    // E068 サクランボ果樹園 (Cherry Orchard): the played card itself is one
    // wood-only field (`card_as_field`, `data/bga-card-specs/E068.json`:
    // counts/plants as 1, wood sown & harvested like grain). Same shape as
    // the D075 registration above, except this card plants as 1 field, not
    // 2. The last-wood vegetable grant is wired in the harvest field phase.
    if id == "E068" {
        crate::card_field::register_card_field(
            &mut ctx.players[player],
            crate::card_field::CardFieldSpec::wood_like_grain(id, 1, 1),
        )
        .map_err(CardZoneError::InvalidMove)?;
    }
    // E080 石の庭 (Rock Garden): the played card itself counts as 1 field
    // but plants stone on 3 independent slots, sown and harvested like
    // vegetables. Same registration funnel as D075/E068 above; stone
    // sowing reaches the field through `engine::stone_sow_cells`.
    if id == "E080" {
        crate::card_field::register_card_field(
            &mut ctx.players[player],
            crate::card_field::CardFieldSpec::stone_like_vegetable(id, 1, 3),
        )
        .map_err(CardZoneError::InvalidMove)?;
    }
    // B113 苗床の管理人, B141 畑の世話人 and E072 アーティチョーク畑 (Artichoke Field): the played card itself is one
    // standard field (`card_as_field`, `data/bga-card-specs/E072.json`).
    // Every engine play path — the action-space arms and the granted-action
    // resolvers alike — funnels through this zone move, so the virtual field
    // is registered exactly once per play, before any later sow or harvest
    // can address it. Duplicate registration fails closed (a deck holds one
    // copy), and the spec is the shared `CardFieldSpec::standard` shape
    // (counts/plants as 1, any crop, normal sow/harvest stacks).
    if matches!(id, "B113" | "B141" | "E072") {
        crate::card_field::register_card_field(
            &mut ctx.players[player],
            crate::card_field::CardFieldSpec::standard(id),
        )
        .map_err(CardZoneError::InvalidMove)?;
    }
    // C070 レタス畑 (Lettuce Patch): the played card itself is one vegetable-
    // only field (`card_as_field`, `data/bga-card-specs/C070.json`), not a
    // farmyard grid cell. Same shape as the E072 registration above: every
    // engine play path funnels through this zone move, so the virtual field
    // is registered exactly once per play, before any later sow or harvest
    // can address it. Duplicate registration fails closed (a deck holds one
    // copy), and the spec is the shared `CardFieldSpec::vegetable_only`
    // shape (counts/plants as 1, vegetables only, vegetable stack sizes).
    if id == "C070" {
        crate::card_field::register_card_field(
            &mut ctx.players[player],
            crate::card_field::CardFieldSpec::vegetable_only("C070"),
        )
        .map_err(CardZoneError::InvalidMove)?;
    }
    // D025 魔女の踊り場 (Witch's Dance Floor): one of the card's three roles is
    // a sowable field — the played card itself, never a farmyard tile (ledger
    // `card_text` 「このカードは種をまける畑であり」, `post_play.notes` of
    // `data/bga-card-specs/D025.json`, docs/rule-decisions.md 2026-12-14
    // Lane-C Batch C0 and 2026-12-21 `multi_type_counting`). The registration
    // rides this same funnel as C070/D075/B113/B141/E072, so every engine play
    // path installs the field exactly once before any later Sow can address it
    // through `engine::card_field_sow_cell`. The shared
    // [`crate::multi_role_card_ops::register_on_play_card_field`] helper is a
    // no-op for every other card, and its `CardFieldSpec::standard` shape
    // (counts/plants as 1 field, grain or vegetable, standard stack sizes) is
    // the printed "sowable field" role. The other two roles are unaffected:
    // the fireplace side still grants NO conversion or baking (Lookout dev
    // errata for the English misprint, BGG #2592254), and counting the card
    // toward the occupation / fireplace roles stays fail-closed until the
    // per-check role choice exists (BGG #2555413).
    crate::multi_role_card_ops::register_on_play_card_field(&mut ctx.players[player], id)
        .map_err(CardZoneError::InvalidMove)?;
    // Only cards whose effect windows open on the NEXT round need a ledger
    // entry; the shared helper keeps the earliest round (idempotent writes).
    if id == "C143"
        || crate::cards::default_registry()
            .get_by_external(id)
            .is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. }
                    )
                })
            })
    {
        crate::bonus_scoring_ops::record_card_play_round(&mut ctx.players[player], id, round);
    }
    Ok(())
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

/// Single implementation of the printed post-play destination.
///
/// Called once per play, from `card_events::dispatch_play` after the card's
/// own on-play effects resolved. Both encodings (`CardDefinition::post_play`
/// and the legacy `CardEffect::PostPlayPassLeft`) land here through
/// [`crate::post_play_destination::effective_post_play_target`], and the
/// destination seat comes from the canonical clockwise
/// [`crate::post_play_destination::left_neighbor_seat`] helper, so there is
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
    use crate::post_play_destination::{
        effective_post_play_target, left_neighbor_seat, PostPlayTarget,
    };
    let Some(card) = card_set.definition(card_id) else {
        return Ok(());
    };
    if effective_post_play_target(card) != PostPlayTarget::LeftNeighborHand {
        return Ok(());
    }
    if num_players == 0
        || num_players > ctx.players.len()
        || num_players > ctx.cards.hands.len()
        || player >= num_players
    {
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
    // card half-moved; `checked_sub` also handles negative printed points.
    let points = card.points;
    let card_points = ctx.players[player].card_points;
    let new_card_points = card_points.checked_sub(points).ok_or_else(|| {
        CardZoneError::InvalidMove(format!(
            "post-play pass of {card_id}: card_points {card_points} cannot remove {points}"
        ))
    })?;
    move_card(
        ctx,
        card_id,
        CardZone::Played { player },
        CardZone::Hand {
            player: left_neighbor,
        },
    )?;
    ctx.players[player].card_points = new_card_points;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardSet};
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
            discarded: Default::default(),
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
            discarded: Default::default(),
            hands: vec![vec![], vec![]],
            undealt: vec!["A001".into(), "A002".into()],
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
        // C006/C007/D007/E006: 3 players, the canonical clockwise left seat is
        // (p + 1) % 3, so seat 0 passes to seat 1 (not seat 2).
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
        // Card should be in player 1's hand (clockwise left of player 0 in 3p)
        assert!(
            ctx.cards.hands[0].is_empty(),
            "player 0 hand should be empty"
        );
        assert_eq!(
            ctx.players[0].played_cards,
            Vec::<String>::new(),
            "player 0 played should be empty"
        );
        assert_eq!(
            ctx.cards.hands[1],
            vec!["D007"],
            "card should be in player 1's hand"
        );
        assert!(
            ctx.cards.hands[2].is_empty(),
            "player 2 hand should be empty"
        );
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn a002_moves_to_the_left_neighbours_hand_after_play_dispatch() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["A002".into()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 2), Player::new(1, 0)];
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };

        // The play dispatcher resolves A002's on-play effect before this
        // post-play step; this zone scenario verifies the subsequent hand pass.
        play_from_hand(&mut ctx, 0, "A002").unwrap();
        assert_eq!(ctx.players[0].played_cards, vec!["A002"]);
        assert!(ctx.cards.hands[1].is_empty());
        crate::card_zones::handle_post_play_destination(&mut ctx, &set, 0, "A002", 2).unwrap();

        assert!(ctx.players[0].played_cards.is_empty());
        assert_eq!(ctx.cards.hands[1], vec!["A002"]);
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

    /// The declarative `post_play` destination and the `PostPlayPassLeft`
    /// effect must resolve to the same canonical clockwise left seat in
    /// 2/3/4-player games.
    #[test]
    fn post_play_encodings_agree_with_canonical_left() {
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
                        discarded: Default::default(),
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
                    };
                    play_from_hand(&mut ctx, seat, "PASS").unwrap();
                    handle_post_play_destination(&mut ctx, &set, seat, "PASS", players).unwrap();
                    let expected = crate::post_play_destination::left_neighbor_seat(seat, players)
                        .expect("multiplayer game has a left neighbor");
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
            discarded: Default::default(),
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
        };
        play_from_hand(&mut ctx, 0, "SCORE").unwrap();
        handle_post_play_destination(&mut ctx, &set, 0, "SCORE", 3).unwrap();
        assert_eq!(ctx.cards.hands[1], vec!["SCORE".to_string()]);
        assert_eq!(ctx.players[0].card_points, 0);
        // A second call (e.g. a caller that retries the destination step) must
        // neither move the card again nor subtract the points twice.
        handle_post_play_destination(&mut ctx, &set, 0, "SCORE", 3).unwrap();
        assert_eq!(ctx.players[0].card_points, 0);
        assert_eq!(ctx.cards.hands[1].len(), 1);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    /// Negative printed points are removed with the card too: subtracting a
    /// negative card cost restores the owner's cache instead of rejecting it.
    #[test]
    fn post_play_pass_left_handles_negative_points() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "PENALTY".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: -2,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
            }],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["PENALTY".into()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].card_points = -2;
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "PENALTY").unwrap();
        handle_post_play_destination(&mut ctx, &set, 0, "PENALTY", 2).unwrap();
        assert_eq!(ctx.cards.hands[1], vec!["PENALTY".to_string()]);
        assert_eq!(ctx.players[0].card_points, 0);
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
                points: 1,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
            }],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["SCORE".into()], vec![], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        players[0].card_points = i32::MIN;
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "SCORE").unwrap();
        let err = handle_post_play_destination(&mut ctx, &set, 0, "SCORE", 3)
            .expect_err("pass-left must fail when card_points do not cover the card");
        assert!(err.to_string().contains("card_points"), "{err}");
        assert_eq!(ctx.players[0].played_cards, vec!["SCORE".to_string()]);
        assert!(ctx.cards.hands[1].is_empty());
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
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
            discarded: Default::default(),
            hands: vec![vec!["SOLO".into()]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market = vec![];
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "SOLO").unwrap();
        handle_post_play_destination(&mut ctx, &set, 0, "SOLO", 1).unwrap();
        assert_eq!(ctx.players[0].played_cards, vec!["SOLO".to_string()]);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }
}
