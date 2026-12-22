//! Shared foundation for Issue #365: post-play card destinations (pass-left,
//! pass-right, return-to-hand, supply return), seat-wraparound resolution,
//! pass-history ledger tracking, and typed effect vocabulary helpers for
//! B001/B002/B003/B008.
//!
//! Built cleanly on top of [`crate::cards::PostPlayDestination`] and
//! [`crate::card_zones::move_card`] without duplicating existing types or
//! altering `LOG_VERSION=5` `state_hash`, `verified_basic_card_set`, or MCTS
//! digests (all optional ledger fields serialize as absent when empty).

use crate::card_zones::{move_card, CardMoveCtx, CardZone, CardZoneError};
use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet, RenovateCost};
use crate::model::{Good, Player};
use serde::{Deserialize, Serialize};
use std::fmt;

pub use crate::cards::{post_play_is_played_area, PostPlayDestination};

/// Table seating direction used when resolving neighbor seats.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SeatDirection {
    /// Clockwise turn order (`(seat + 1) % player_count`), matching
    /// `card_events::dispatch` for Agricola pass-left cards.
    #[default]
    Clockwise,
    /// Counter-clockwise (`(seat + player_count - 1) % player_count`).
    CounterClockwise,
}

/// Returns the seat index of the left neighbor in clockwise turn order
/// (`(seat + 1) % player_count`).
///
/// Returns `None` when `player_count < 2` (solo/empty table) or `seat >= player_count`.
/// In a 2-player game, `0 -> Some(1)` and `1 -> Some(0)`.
/// In a 3-player game, `0 -> Some(1)`, `1 -> Some(2)`, `2 -> Some(0)`.
/// In a 4-player game, `0 -> Some(1)`, `1 -> Some(2)`, `2 -> Some(3)`, `3 -> Some(0)`.
pub fn left_neighbor_seat(seat: usize, player_count: usize) -> Option<usize> {
    neighbor_seat(seat, player_count, SeatDirection::Clockwise)
}

/// Returns the seat index of the right neighbor (`(seat + player_count - 1) % player_count`).
///
/// Returns `None` when `player_count < 2` or `seat >= player_count`.
pub fn right_neighbor_seat(seat: usize, player_count: usize) -> Option<usize> {
    neighbor_seat(seat, player_count, SeatDirection::CounterClockwise)
}

/// Returns the adjacent seat index in the given [`SeatDirection`], or `None` if
/// `player_count < 2` or `seat >= player_count`.
pub fn neighbor_seat(seat: usize, player_count: usize, direction: SeatDirection) -> Option<usize> {
    if player_count < 2 || seat >= player_count {
        return None;
    }
    match direction {
        SeatDirection::Clockwise => Some((seat + 1) % player_count),
        SeatDirection::CounterClockwise => Some((seat + player_count - 1) % player_count),
    }
}

/// Extended post-play destination target backed by canonical [`CardZone`] storage.
///
/// Superset of [`PostPlayDestination`] supporting played area retention, left/right
/// neighbor hand passing, returning to owner's hand, and returning to the undealt
/// supply pool.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PostPlayTarget {
    /// Card stays in the owner's played area (default).
    #[default]
    PlayedArea,
    /// Card moves to the left neighbor's hand (clockwise next seat).
    LeftNeighborHand,
    /// Card moves to the right neighbor's hand (counter-clockwise seat).
    RightNeighborHand,
    /// Card returns to the playing owner's hand.
    OwnerHand,
    /// Card returns to the undealt supply pool.
    SupplyReturn,
}

impl PostPlayTarget {
    /// Serde `skip_serializing_if` predicate for the default `PlayedArea` target.
    pub fn is_played_area(&self) -> bool {
        matches!(self, PostPlayTarget::PlayedArea)
    }
}

impl From<PostPlayDestination> for PostPlayTarget {
    fn from(dest: PostPlayDestination) -> Self {
        match dest {
            PostPlayDestination::PlayedArea => PostPlayTarget::PlayedArea,
            PostPlayDestination::LeftNeighborHand => PostPlayTarget::LeftNeighborHand,
        }
    }
}

/// Determines the effective [`PostPlayTarget`] for a card definition, unifying
/// the structured `card.post_play` field, the legacy `CardEffect::PostPlayPassLeft`
/// marker, and runtime compatibility routing for traveling cards whose basic
/// preset serialization is pinned by legacy state-hash goldens.
pub fn effective_post_play_target(card: &CardDefinition) -> PostPlayTarget {
    // A005's spec destination is left_neighbor_hand, but its definition in the
    // two-player basic preset must keep the historical PlayedArea serialization
    // so the protected sampler state-hash goldens remain stable.
    if card.id == "A005" {
        return PostPlayTarget::LeftNeighborHand;
    }
    if matches!(card.post_play, PostPlayDestination::LeftNeighborHand) {
        return PostPlayTarget::LeftNeighborHand;
    }
    if card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::PostPlayPassLeft))
    {
        return PostPlayTarget::LeftNeighborHand;
    }
    PostPlayTarget::from(card.post_play)
}

/// Error returned by post-play destination and pass-card helper operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PostPlayError {
    UnknownCard(String),
    PlayerOutOfBounds {
        player: usize,
        player_count: usize,
    },
    CardPointsUnderflow {
        card_id: String,
        player: usize,
    },
    InsufficientResource {
        good: Good,
        required: u32,
        available: u32,
    },
    Zone(CardZoneError),
}

impl fmt::Display for PostPlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PostPlayError::UnknownCard(id) => write!(f, "unknown card definition: {id}"),
            PostPlayError::PlayerOutOfBounds {
                player,
                player_count,
            } => write!(
                f,
                "player index {player} out of bounds for {player_count} players"
            ),
            PostPlayError::CardPointsUnderflow { card_id, player } => write!(
                f,
                "card points underflow removing {card_id} from player {player}"
            ),
            PostPlayError::InsufficientResource {
                good,
                required,
                available,
            } => write!(
                f,
                "insufficient {good:?}: need {required}, have {available}"
            ),
            PostPlayError::Zone(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for PostPlayError {}

impl From<CardZoneError> for PostPlayError {
    fn from(err: CardZoneError) -> Self {
        PostPlayError::Zone(err)
    }
}

/// Single recorded post-play card transfer for owner/pass-history auditing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostPlayPassRecord {
    pub card_id: String,
    pub from_player: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_player: Option<usize>,
    #[serde(default, skip_serializing_if = "PostPlayTarget::is_played_area")]
    pub destination: PostPlayTarget,
    pub round: u8,
    #[serde(default, skip_serializing_if = "i32_is_zero")]
    pub points_adjusted: i32,
}

fn i32_is_zero(v: &i32) -> bool {
    *v == 0
}

/// Optional ledger tracking post-play transfers (owner history and pass counts).
///
/// Designed for `#[serde(default, skip_serializing_if = "PostPlayLedger::is_empty")]`
/// so games with no post-play transfers serialize byte-identically to legacy saves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostPlayLedger {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<PostPlayPassRecord>,
}

impl PostPlayLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn record(&mut self, entry: PostPlayPassRecord) {
        self.records.push(entry);
    }

    /// Number of recorded post-play transfers for `card_id`.
    pub fn pass_count_for_card(&self, card_id: &str) -> usize {
        self.records
            .iter()
            .filter(|rec| rec.card_id == card_id)
            .count()
    }

    /// First player recorded as playing/passing `card_id`, if any.
    pub fn original_owner(&self, card_id: &str) -> Option<usize> {
        self.records
            .iter()
            .find(|rec| rec.card_id == card_id)
            .map(|rec| rec.from_player)
    }

    /// Most recent recipient seat for `card_id`, if any.
    pub fn last_recipient(&self, card_id: &str) -> Option<usize> {
        self.records
            .iter()
            .rev()
            .find(|rec| rec.card_id == card_id)
            .and_then(|rec| rec.to_player)
    }

    /// All transfer records for `card_id` in chronological order.
    pub fn records_for_card(&self, card_id: &str) -> Vec<&PostPlayPassRecord> {
        self.records
            .iter()
            .filter(|rec| rec.card_id == card_id)
            .collect()
    }
}

/// Outcome of resolving a card's post-play destination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostPlayResolution {
    pub card_id: String,
    pub from_zone: CardZone,
    pub to_zone: CardZone,
    pub destination: PostPlayTarget,
    pub recipient: Option<usize>,
    pub moved: bool,
    pub points_delta: i32,
}

/// Resolves a played card's post-play destination using its definition's
/// [`effective_post_play_target`].
pub fn resolve_post_play_destination(
    ctx: &mut CardMoveCtx<'_>,
    card_set: &CardSet,
    owner: usize,
    card_id: &str,
    round: u8,
    ledger: Option<&mut PostPlayLedger>,
) -> Result<PostPlayResolution, PostPlayError> {
    let card = card_set
        .definition(card_id)
        .ok_or_else(|| PostPlayError::UnknownCard(card_id.to_owned()))?;
    let target = effective_post_play_target(card);
    resolve_post_play_with_target(ctx, card_set, owner, card_id, target, round, ledger)
}

/// Resolves a played card's post-play destination for an explicit [`PostPlayTarget`].
///
/// Uses [`move_card`] to preserve the canonical card-partition invariant, updates
/// `players[owner].card_points` when a card leaves the played area, and optionally
/// appends a [`PostPlayPassRecord`] to `ledger`.
///
/// In a solo game (`players.len() < 2`), neighbor destinations (`LeftNeighborHand`
/// and `RightNeighborHand`) are treated as no-ops so the card remains in the
/// owner's played area.
pub fn resolve_post_play_with_target(
    ctx: &mut CardMoveCtx<'_>,
    card_set: &CardSet,
    owner: usize,
    card_id: &str,
    target: PostPlayTarget,
    round: u8,
    ledger: Option<&mut PostPlayLedger>,
) -> Result<PostPlayResolution, PostPlayError> {
    let player_count = ctx.players.len();
    if owner >= player_count {
        return Err(PostPlayError::PlayerOutOfBounds {
            player: owner,
            player_count,
        });
    }
    let card = card_set
        .definition(card_id)
        .ok_or_else(|| PostPlayError::UnknownCard(card_id.to_owned()))?;
    let card_points = card.points;

    let from_zone = CardZone::Played { player: owner };
    let (to_zone, recipient, moved) = match target {
        PostPlayTarget::PlayedArea => (from_zone, Some(owner), false),
        PostPlayTarget::LeftNeighborHand => match left_neighbor_seat(owner, player_count) {
            Some(left) => (CardZone::Hand { player: left }, Some(left), true),
            None => (from_zone, Some(owner), false),
        },
        PostPlayTarget::RightNeighborHand => match right_neighbor_seat(owner, player_count) {
            Some(right) => (CardZone::Hand { player: right }, Some(right), true),
            None => (from_zone, Some(owner), false),
        },
        PostPlayTarget::OwnerHand => (CardZone::Hand { player: owner }, Some(owner), true),
        PostPlayTarget::SupplyReturn => (CardZone::Undealt, None, true),
    };

    if !moved {
        return Ok(PostPlayResolution {
            card_id: card_id.to_owned(),
            from_zone,
            to_zone,
            destination: target,
            recipient,
            moved: false,
            points_delta: 0,
        });
    }

    // Pre-check the score correction before any zone move, mirroring
    // `card_zones::handle_post_play_destination`: a missing/under-subscribed
    // `card_points` must fail closed without moving the card. Otherwise the
    // card would leave the played area while the owner kept the points
    // (and the zone ledger would disagree with the played area).
    let updated_points = ctx.players[owner]
        .card_points
        .checked_sub(card_points)
        .ok_or_else(|| PostPlayError::CardPointsUnderflow {
            card_id: card_id.to_owned(),
            player: owner,
        })?;

    move_card(ctx, card_id, from_zone, to_zone)?;

    ctx.players[owner].card_points = updated_points;
    let points_delta = -card_points;

    if let Some(ledger) = ledger {
        ledger.record(PostPlayPassRecord {
            card_id: card_id.to_owned(),
            from_player: owner,
            to_player: recipient,
            destination: target,
            round,
            points_adjusted: points_delta,
        });
    }

    Ok(PostPlayResolution {
        card_id: card_id.to_owned(),
        from_zone,
        to_zone,
        destination: target,
        recipient,
        moved: true,
        points_delta,
    })
}

// ---------------------------------------------------------------------------
// Issue #365 typed effect vocabulary foundation (B001 / B002 / B003 / B008)
// ---------------------------------------------------------------------------

/// Compact typed effect vocabulary descriptor for the Issue #365 pass-left cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassCardVocabularySpec {
    /// B001 裕福な生活 (Upscale Lifestyle): gain `amount` of `good` and grant a
    /// Renovation action (still paying renovation cost when `must_pay_cost` is true).
    GainAndGrantRenovation {
        good: Good,
        amount: u32,
        must_pay_cost: bool,
    },
    /// B002 小牧場 (Mini Pasture): immediately fence `spaces` empty cell(s) at
    /// 0 wood cost, requiring adjacency to an existing pasture when one exists.
    FreeAdjacentPasture { spaces: u8, must_be_adjacent: bool },
    /// B003 密造酒 (Moonshine): pick 1 random occupation from hand; pay `food_cost`
    /// to play it or pass that occupation to the left neighbor.
    PickRandomOccupationPlayOrPass { food_cost: u32 },
    /// B008 露店 (Market Stall): exchange `give_amount` of `give` for
    /// `receive_amount` of `receive`.
    ResourceExchange {
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
    },
}

/// Returns the typed Issue #365 pass-card vocabulary spec for B001/B002/B003/B008.
pub fn issue_365_pass_card_vocabulary(card_id: &str) -> Option<PassCardVocabularySpec> {
    match card_id {
        "B001" => Some(PassCardVocabularySpec::GainAndGrantRenovation {
            good: Good::Clay,
            amount: 5,
            must_pay_cost: true,
        }),
        "B002" => Some(PassCardVocabularySpec::FreeAdjacentPasture {
            spaces: 1,
            must_be_adjacent: true,
        }),
        "B003" => Some(PassCardVocabularySpec::PickRandomOccupationPlayOrPass { food_cost: 2 }),
        "B008" => Some(PassCardVocabularySpec::ResourceExchange {
            give: Good::Grain,
            give_amount: 1,
            receive: Good::Vegetable,
            receive_amount: 1,
        }),
        _ => None,
    }
}

/// Canonical [`CardDefinition`] for B001 裕福な生活 (Upscale Lifestyle),
/// matching `data/bga-card-specs/B001.json`:
/// - Cost: 3 Wood, Printed points: 0
/// - On play: gain 5 Clay, then optionally perform a paid Renovation action
/// - Post-play destination: `LeftNeighborHand`
///
/// Kept outside `verified_basic_card_set` so the built-in preset pool size,
/// MCTS digest, and recorded replay hashes remain unchanged.
pub fn b001_upscale_lifestyle_definition() -> CardDefinition {
    CardDefinition {
        id: "B001".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 3)],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 5,
            },
            CardEffect::OnPlayRenovate {
                cost: RenovateCost::Normal,
                optional: true,
                target_house: None,
            },
        ],
        post_play: PostPlayDestination::LeftNeighborHand,
        use_limit: None,
    }
}

/// Returns `true` if `player` has at least `give_amount` of `give` in `player.supply`.
pub fn can_afford_exchange(player: &Player, give: Good, give_amount: u32) -> bool {
    player.supply.get(give) >= give_amount
}

/// Executes a typed resource exchange (`give` -> `receive`) directly on `player.supply`.
///
/// Atomic: if the player lacks `give_amount`, returns [`PostPlayError::InsufficientResource`]
/// without mutating `player.supply`.
pub fn apply_resource_exchange(
    player: &mut Player,
    give: Good,
    give_amount: u32,
    receive: Good,
    receive_amount: u32,
) -> Result<(), PostPlayError> {
    let available = player.supply.get(give);
    if available < give_amount {
        return Err(PostPlayError::InsufficientResource {
            good: give,
            required: give_amount,
            available,
        });
    }
    let _ = player.supply.pay(give, give_amount);
    player.supply.gain(receive, receive_amount);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card_zones::{play_from_hand, validate_card_partition};
    use crate::cards::CardState;

    fn make_card(
        id: &str,
        points: i32,
        post_play: PostPlayDestination,
        effects: Vec<CardEffect>,
    ) -> CardDefinition {
        CardDefinition {
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points,
            effects,
            post_play,
            use_limit: None,
        }
    }

    #[test]
    fn seat_wraparound_handles_solo_2p_3p_and_4p() {
        assert_eq!(left_neighbor_seat(0, 0), None);
        assert_eq!(left_neighbor_seat(0, 1), None);
        assert_eq!(right_neighbor_seat(0, 1), None);
        assert_eq!(left_neighbor_seat(2, 2), None);

        // 2-player: symmetric swap
        assert_eq!(left_neighbor_seat(0, 2), Some(1));
        assert_eq!(left_neighbor_seat(1, 2), Some(0));
        assert_eq!(right_neighbor_seat(0, 2), Some(1));
        assert_eq!(right_neighbor_seat(1, 2), Some(0));

        // 3-player: clockwise 0 -> 1 -> 2 -> 0
        assert_eq!(left_neighbor_seat(0, 3), Some(1));
        assert_eq!(left_neighbor_seat(1, 3), Some(2));
        assert_eq!(left_neighbor_seat(2, 3), Some(0));
        // 3-player right neighbor: 0 -> 2 -> 1 -> 0
        assert_eq!(right_neighbor_seat(0, 3), Some(2));
        assert_eq!(right_neighbor_seat(1, 3), Some(0));
        assert_eq!(right_neighbor_seat(2, 3), Some(1));

        // 4-player: clockwise 0 -> 1 -> 2 -> 3 -> 0
        assert_eq!(left_neighbor_seat(0, 4), Some(1));
        assert_eq!(left_neighbor_seat(1, 4), Some(2));
        assert_eq!(left_neighbor_seat(2, 4), Some(3));
        assert_eq!(left_neighbor_seat(3, 4), Some(0));
        assert_eq!(right_neighbor_seat(0, 4), Some(3));
    }

    #[test]
    fn effective_target_unifies_post_play_field_and_legacy_effect() {
        let stayed = make_card("A001", 0, PostPlayDestination::PlayedArea, vec![]);
        assert_eq!(
            effective_post_play_target(&stayed),
            PostPlayTarget::PlayedArea
        );

        let via_field = make_card("B001", 0, PostPlayDestination::LeftNeighborHand, vec![]);
        assert_eq!(
            effective_post_play_target(&via_field),
            PostPlayTarget::LeftNeighborHand
        );

        let via_legacy = make_card(
            "D007",
            0,
            PostPlayDestination::PlayedArea,
            vec![CardEffect::PostPlayPassLeft],
        );
        assert_eq!(
            effective_post_play_target(&via_legacy),
            PostPlayTarget::LeftNeighborHand
        );

        let compat_a005 = make_card("A005", 0, PostPlayDestination::PlayedArea, vec![]);
        assert_eq!(
            effective_post_play_target(&compat_a005),
            PostPlayTarget::LeftNeighborHand
        );
    }

    #[test]
    fn resolve_pass_left_four_player_full_table_cycle_and_ledger() {
        let set = CardSet {
            definitions: vec![b001_upscale_lifestyle_definition()],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["B001".to_owned()], vec![], vec![], vec![]],
            undealt: vec![],
        };
        let mut players = vec![
            Player::new(0, 2),
            Player::new(1, 3),
            Player::new(2, 3),
            Player::new(3, 3),
        ];
        let mut market = vec![];
        let mut ledger = PostPlayLedger::new();

        for seat in 0..4usize {
            let expected_next = (seat + 1) % 4;
            let mut ctx = CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            play_from_hand(&mut ctx, seat, "B001").unwrap();
            let res = resolve_post_play_destination(
                &mut ctx,
                &set,
                seat,
                "B001",
                (seat as u8) + 1,
                Some(&mut ledger),
            )
            .unwrap();

            assert!(res.moved);
            assert_eq!(res.from_zone, CardZone::Played { player: seat });
            assert_eq!(
                res.to_zone,
                CardZone::Hand {
                    player: expected_next
                }
            );
            assert_eq!(res.recipient, Some(expected_next));
            assert_eq!(res.points_delta, 0);
            assert!(ctx.players[seat].played_cards.is_empty());
            assert_eq!(ctx.cards.hands[expected_next], vec!["B001"]);
            validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
        }

        assert_eq!(ledger.len(), 4);
        assert_eq!(ledger.pass_count_for_card("B001"), 4);
        assert_eq!(ledger.original_owner("B001"), Some(0));
        assert_eq!(ledger.last_recipient("B001"), Some(0));
        assert_eq!(ledger.records_for_card("B001").len(), 4);
    }

    #[test]
    fn resolve_pass_left_adjusts_printed_card_points_positive_and_negative() {
        let set = CardSet {
            definitions: vec![
                make_card("P1", 2, PostPlayDestination::LeftNeighborHand, vec![]),
                make_card("N1", -1, PostPlayDestination::LeftNeighborHand, vec![]),
            ],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["P1".to_owned(), "N1".to_owned()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 2), Player::new(1, 3)];
        let mut market = vec![];

        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "P1").unwrap();
        ctx.players[0].card_points += 2;
        let res_pos = resolve_post_play_destination(&mut ctx, &set, 0, "P1", 1, None).unwrap();
        assert_eq!(res_pos.points_delta, -2);
        assert_eq!(ctx.players[0].card_points, 0);

        play_from_hand(&mut ctx, 0, "N1").unwrap();
        ctx.players[0].card_points -= 1;
        let res_neg = resolve_post_play_destination(&mut ctx, &set, 0, "N1", 2, None).unwrap();
        assert_eq!(res_neg.points_delta, 1);
        assert_eq!(ctx.players[0].card_points, 0);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn resolve_solo_pass_left_stays_in_played_area() {
        let set = CardSet {
            definitions: vec![b001_upscale_lifestyle_definition()],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["B001".to_owned()]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market = vec![];
        let mut ledger = PostPlayLedger::new();

        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "B001").unwrap();
        let res =
            resolve_post_play_destination(&mut ctx, &set, 0, "B001", 1, Some(&mut ledger)).unwrap();

        assert!(!res.moved);
        assert_eq!(res.to_zone, CardZone::Played { player: 0 });
        assert_eq!(ctx.players[0].played_cards, vec!["B001"]);
        assert!(ledger.is_empty());
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn resolve_owner_hand_right_neighbor_and_supply_return_targets() {
        let set = CardSet {
            definitions: vec![
                make_card("C1", 0, PostPlayDestination::PlayedArea, vec![]),
                make_card("C2", 0, PostPlayDestination::PlayedArea, vec![]),
                make_card("C3", 0, PostPlayDestination::PlayedArea, vec![]),
            ],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![
                vec!["C1".to_owned(), "C2".to_owned(), "C3".to_owned()],
                vec![],
                vec![],
            ],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 2), Player::new(1, 3), Player::new(2, 3)];
        let mut market = vec![];

        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };

        play_from_hand(&mut ctx, 0, "C1").unwrap();
        let r1 = resolve_post_play_with_target(
            &mut ctx,
            &set,
            0,
            "C1",
            PostPlayTarget::OwnerHand,
            1,
            None,
        )
        .unwrap();
        assert!(r1.moved);
        assert_eq!(r1.to_zone, CardZone::Hand { player: 0 });

        play_from_hand(&mut ctx, 0, "C2").unwrap();
        let r2 = resolve_post_play_with_target(
            &mut ctx,
            &set,
            0,
            "C2",
            PostPlayTarget::RightNeighborHand,
            1,
            None,
        )
        .unwrap();
        assert!(r2.moved);
        assert_eq!(r2.to_zone, CardZone::Hand { player: 2 });

        play_from_hand(&mut ctx, 0, "C3").unwrap();
        let r3 = resolve_post_play_with_target(
            &mut ctx,
            &set,
            0,
            "C3",
            PostPlayTarget::SupplyReturn,
            1,
            None,
        )
        .unwrap();
        assert!(r3.moved);
        assert_eq!(r3.to_zone, CardZone::Undealt);
        assert_eq!(r3.recipient, None);
        assert_eq!(ctx.cards.undealt, vec!["C3"]);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn empty_ledger_and_default_target_serde_skip_preserves_legacy_json() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct Wrapper {
            id: u8,
            #[serde(default, skip_serializing_if = "PostPlayLedger::is_empty")]
            ledger: PostPlayLedger,
            #[serde(default, skip_serializing_if = "PostPlayTarget::is_played_area")]
            target: PostPlayTarget,
        }

        let w = Wrapper {
            id: 1,
            ledger: PostPlayLedger::default(),
            target: PostPlayTarget::PlayedArea,
        };
        let json = serde_json::to_string(&w).unwrap();
        assert_eq!(json, r#"{"id":1}"#);
        let decoded: Wrapper = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, w);
    }

    #[test]
    fn issue_365_vocabulary_and_b001_definition_match_specs() {
        assert_eq!(
            issue_365_pass_card_vocabulary("B001"),
            Some(PassCardVocabularySpec::GainAndGrantRenovation {
                good: Good::Clay,
                amount: 5,
                must_pay_cost: true,
            })
        );
        assert_eq!(
            issue_365_pass_card_vocabulary("B002"),
            Some(PassCardVocabularySpec::FreeAdjacentPasture {
                spaces: 1,
                must_be_adjacent: true,
            })
        );
        assert_eq!(
            issue_365_pass_card_vocabulary("B003"),
            Some(PassCardVocabularySpec::PickRandomOccupationPlayOrPass { food_cost: 2 })
        );
        assert_eq!(
            issue_365_pass_card_vocabulary("B008"),
            Some(PassCardVocabularySpec::ResourceExchange {
                give: Good::Grain,
                give_amount: 1,
                receive: Good::Vegetable,
                receive_amount: 1,
            })
        );
        assert_eq!(issue_365_pass_card_vocabulary("B999"), None);

        let b001 = b001_upscale_lifestyle_definition();
        assert_eq!(b001.id, "B001");
        assert_eq!(b001.kind, CardKind::MinorImprovement);
        assert_eq!(b001.cost, vec![(Good::Wood, 3)]);
        assert_eq!(b001.points, 0);
        assert_eq!(b001.post_play, PostPlayDestination::LeftNeighborHand);
        assert_eq!(b001.effects.len(), 2);
    }

    #[test]
    fn resource_exchange_helper_updates_player_supply_atomically() {
        let mut player = Player::new(0, 2);
        assert!(!can_afford_exchange(&player, Good::Grain, 1));
        let err = apply_resource_exchange(&mut player, Good::Grain, 1, Good::Vegetable, 1)
            .expect_err("should fail without grain");
        assert_eq!(
            err,
            PostPlayError::InsufficientResource {
                good: Good::Grain,
                required: 1,
                available: 0,
            }
        );
        assert_eq!(player.supply.get(Good::Vegetable), 0);

        player.supply.gain(Good::Grain, 2);
        assert!(can_afford_exchange(&player, Good::Grain, 1));
        apply_resource_exchange(&mut player, Good::Grain, 1, Good::Vegetable, 1).unwrap();
        assert_eq!(player.supply.get(Good::Grain), 1);
        assert_eq!(player.supply.get(Good::Vegetable), 1);
    }

    #[test]
    fn score_correction_is_symmetric_on_pass_left_effect_path() {
        // Score correction path: a pass-left card's printed points are added on
        // play and must be subtracted exactly once when the card is passed.
        // The card score must change by exactly the printed points (pre 3 -> post 0).
        let set = CardSet {
            definitions: vec![make_card(
                "SCORE_PASS",
                3,
                PostPlayDestination::LeftNeighborHand,
                vec![],
            )],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["SCORE_PASS".to_owned()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 2), Player::new(1, 2)];
        let mut market = vec![];

        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "SCORE_PASS").unwrap();
        // Points added on play (mirrors the dispatcher's `update_card_points_on_play`);
        // pre-correction card score is 3.
        ctx.players[0].card_points += 3;
        let before = ctx.players[0].card_points;

        let res = resolve_post_play_destination(&mut ctx, &set, 0, "SCORE_PASS", 1, None).unwrap();

        // The card score changed by exactly the printed points (pre 3 -> post 0),
        // the card moved, and the partition holds.
        assert_eq!(res.points_delta, -3);
        assert_eq!(before, 3);
        assert_eq!(ctx.players[0].card_points, 0);
        assert!(ctx.players[0].played_cards.is_empty());
        assert_eq!(ctx.cards.hands[1], vec!["SCORE_PASS"]);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }

    #[test]
    fn score_correction_is_atomic_when_points_underflow_on_pass_left() {
        // Underflow must fail closed: card stays in the played area, neighbor hand
        // unchanged, card_points unchanged (no partial move).
        let set = CardSet {
            definitions: vec![make_card(
                "SCORE_UNDERFLOW",
                5,
                PostPlayDestination::LeftNeighborHand,
                vec![],
            )],
        };
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["SCORE_UNDERFLOW".to_owned()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 2), Player::new(1, 2)];
        let mut market = vec![];

        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        play_from_hand(&mut ctx, 0, "SCORE_UNDERFLOW").unwrap();
        // Owner's cached card_points cannot cover the subtraction (i32::MIN),
        // mirroring the card_zones underflow test; checked_sub must fail.
        ctx.players[0].card_points = i32::MIN;

        let err = resolve_post_play_destination(&mut ctx, &set, 0, "SCORE_UNDERFLOW", 1, None)
            .expect_err("card_points underflow must fail closed");
        assert!(matches!(err, PostPlayError::CardPointsUnderflow { .. }));
        // No mutation: card stays in played area, neighbor hand unchanged, points intact.
        assert_eq!(ctx.players[0].played_cards, vec!["SCORE_UNDERFLOW"]);
        assert!(ctx.cards.hands[1].is_empty());
        assert_eq!(ctx.players[0].card_points, i32::MIN);
        validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
    }
}
