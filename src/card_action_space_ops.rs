//! Card-as-action-space and dynamic conditional action-space foundation (`A039`, `A162`, `D116`, `E161`).
//!
//! Provides a reusable registry for played cards that act as action spaces (public or owner-only,
//! fixed-reward or personal accumulation spaces, and conditionally enabled spaces) plus the
//! passive `allow_major_via_minor` rule required by `E161` (Elder Baker).

use crate::model::{Good, PublicState, Space, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const A162_REWARD: [(Good, u32); 2] = [(Good::Clay, 2), (Good::Wood, 3)];

pub(crate) fn a162_owns_gap(public: &PublicState, seat: usize) -> bool {
    public.players.len() == 4
        && public
            .players
            .get(seat)
            .is_some_and(|player| player.played_cards.iter().any(|card| card == "A162"))
}

pub(crate) fn a162_is_in_play(public: &PublicState) -> bool {
    (0..public.players.len()).any(|seat| a162_owns_gap(public, seat))
}

/// Worker positions and the Bassinet window are part of A162's
/// availability, even though the original v5 compatibility view omits them.
pub(crate) fn a162_replay_state_matches(saved: &PublicState, actual: &PublicState) -> bool {
    let gap = Space::ForestClayGap;
    let counts_match = [Space::Forest, Space::ClayPit, gap]
        .into_iter()
        .all(|space| saved.space_occupants.get(&space) == actual.space_occupants.get(&space));
    let bassinet_flags_match = saved
        .players
        .iter()
        .zip(&actual.players)
        .all(|(a, b)| a.bassinet_first_occupied_used == b.bassinet_first_occupied_used);
    counts_match
        && saved.space_occupant_owner.get(&gap) == actual.space_occupant_owner.get(&gap)
        && saved.first_non_accum_space_used == actual.first_non_accum_space_used
        && bassinet_flags_match
}

/// A blocked source tile with its worker returned home is not occupied.
pub(crate) fn a162_sources_occupied(public: &PublicState) -> bool {
    [Space::Forest, Space::ClayPit]
        .into_iter()
        .all(|space| public.space_occupants.get(&space).copied().unwrap_or(0) > 0)
}

/// Check the original entry and any legal A025 share, independent of the
/// current actor and the current Forest/Clay Pit occupants.
pub(crate) fn a162_gap_history_is_valid(public: &PublicState) -> bool {
    let gap = Space::ForestClayGap;
    if !public.used.contains(&gap) {
        return true;
    }
    let history = &public.round_placement_history;
    let Some(first) = history.records.iter().find(|record| record.space == gap) else {
        return false;
    };
    if !a162_owns_gap(public, first.player) {
        return false;
    }
    let mut active = history
        .records
        .iter()
        .filter(|record| record.currently_occupies(gap));
    let is_bassinet_sharer = |seat: usize| {
        public.players.get(seat).is_some_and(|player| {
            seat != first.player
                && public.first_non_accum_space_used == Some(gap)
                && player.bassinet_first_occupied_used
                && player.played_cards.iter().any(|id| id == "A025")
        })
    };
    let registered_owner = public.space_occupant_owner.get(&gap).copied();
    let count = public.space_occupants.get(&gap).copied().unwrap_or(0);
    match (active.next(), active.next(), active.next()) {
        (None, None, None) => {
            count == 0 && registered_owner.is_none() && history.is_blocked_after_retrieval(gap)
        }
        (Some(only), None, None) => {
            count == 1
                && registered_owner == Some(only.player)
                && (only.player == first.player || is_bassinet_sharer(only.player))
        }
        (Some(original), Some(sharer), None) => {
            count == 2
                && registered_owner == Some(first.player)
                && original.player == first.player
                && is_bassinet_sharer(sharer.player)
        }
        _ => false,
    }
}

/// The original placement belongs to the Forest Tallyman owner. The
/// ordinary worker bookkeeping records usage, occupancy, and return.
pub(crate) fn a162_gap_open(public: &PublicState, seat: usize) -> bool {
    a162_owns_gap(public, seat)
        && a162_sources_occupied(public)
        && !public.used.contains(&Space::ForestClayGap)
}

/// Access policy for a card-provided action space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpaceAccess {
    /// Only the card's owner may place a worker on this space (`A162`, `D116`, `E161`).
    OwnerOnly,
    /// Any player may place a worker on this space (`A039`).
    AllPlayers,
}

/// Logical identifier for a board space referenced by dynamic availability predicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BoardSpaceRef {
    Forest,
    ClayPit,
}

/// Snapshot of which board spaces are currently occupied in the active round.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardOccupancySnapshot {
    pub forest_occupied: bool,
    pub clay_pit_occupied: bool,
}

impl BoardOccupancySnapshot {
    pub fn is_occupied(&self, space: BoardSpaceRef) -> bool {
        match space {
            BoardSpaceRef::Forest => self.forest_occupied,
            BoardSpaceRef::ClayPit => self.clay_pit_occupied,
        }
    }
}

/// Availability condition governing when a card action space can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpaceAvailability {
    /// Always available while unoccupied in the current round.
    Always,
    /// Available only while both referenced board spaces are currently occupied (`A162`).
    BothBoardSpacesOccupied {
        first: BoardSpaceRef,
        second: BoardSpaceRef,
    },
}

/// Transfer required from a non-owner actor to the card owner before using the space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonOwnerToll {
    pub good: Good,
    pub amount: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSpaceExchangeOption {
    pub give: Vec<(Good, u32)>,
    pub receive: Vec<(Good, u32)>,
}

/// Reward granted when a worker uses a card-provided action space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardSpaceEffect {
    /// Grant fixed bonus points to the actor (`A039`).
    BonusPoints(i32),
    /// Grant fixed resources to the actor (`A162`, `E161`).
    FixedResources(Vec<(Good, u32)>),
    /// Reward whose size depends on who uses the space, plus a share that the
    /// owner collects from the general supply whenever a visitor uses it
    /// (`C162` 森林所有者: owner use is `owner_use`, a visitor's use pays
    /// `visitor_use` to the actor and `owner_share` to the owner).
    OwnerUseOrVisitorShare {
        /// Goods granted to the card owner when the owner uses the space.
        owner_use: Vec<(Good, u32)>,
        /// Goods granted to a non-owner actor.
        visitor_use: Vec<(Good, u32)>,
        /// Goods granted to the owner from the general supply when a
        /// non-owner actor uses the space.
        owner_share: Vec<(Good, u32)>,
    },
    /// Personal accumulation space that refills `per_round` of `good` each round and
    /// optionally resets to 0 when a Quarry (stone accumulation space) is newly revealed (`D116`).
    PersonalAccumulation {
        good: Good,
        per_round: u32,
        reset_on_quarry_reveal: bool,
    },
    ChoiceExchange(Vec<CardSpaceExchangeOption>),
    Collector {
        uses: u8,
    },
    /// Grant the actor 1 of each building resource type already present in
    /// their stock at resolution time (`E081`, Issue #3733).
    OneEachPresentBuildingResource,
}

/// Runtime state of a single card-provided action space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardActionSpace {
    pub card_id: String,
    pub owner_seat: usize,
    pub access: SpaceAccess,
    pub availability: SpaceAvailability,
    pub non_owner_toll: Option<NonOwnerToll>,
    pub effect: CardSpaceEffect,
    pub accumulated_goods: u32,
    pub occupied_by: Option<usize>,
}

/// Reason a player cannot currently use a card action space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceUseBlockReason {
    UnknownCardSpace(String),
    AlreadyOccupied {
        by_seat: usize,
    },
    OwnerOnly {
        owner_seat: usize,
    },
    RequiredBoardSpacesUnoccupied,
    InsufficientToll {
        good: Good,
        required: u32,
        have: u32,
    },
    NoAffordableExchangeOption,
    InvalidExchangeOption {
        index: usize,
        count: usize,
    },
    InsufficientExchangeCost {
        good: Good,
        required: u32,
        have: u32,
    },
    UnexpectedExchangeChoice,
    UsesExhausted,
}

/// Outcome returned when a worker successfully uses a card action space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSpaceUseOutcome {
    pub card_id: String,
    pub actor_seat: usize,
    pub owner_seat: usize,
    pub toll_paid: Option<(Good, u32)>,
    pub resources_gained: Vec<(Good, u32)>,
    /// Goods the owner additionally received from the general supply because
    /// another player used the space (`C162`). Empty in every other case.
    pub owner_resources_gained: Vec<(Good, u32)>,
    pub bonus_points_gained: i32,
    pub collector_mask: Option<u16>,
}

/// Outcome of a Quarry reveal event resetting eligible personal accumulation spaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarryResetOutcome {
    pub card_id: String,
    pub owner_seat: usize,
    pub good: Good,
    pub discarded_amount: u32,
}

/// Major improvement identifiers that may be unlocked for Minor Improvement actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MajorImprovementId {
    StoneOven,
    BasketmakersWorkshop,
}

/// One granted minor-to-major build override: `seat` may build `major` on a
/// Minor Improvement action because the owner played `source_cards`.
///
/// Stored as a plain entry list (not a keyed map) so the serde JSON
/// representation stays string-keyed (`serde_json` cannot serialize tuple
/// map keys, and saving a game with `E161` played must not fail).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinorActionMajorOverride {
    pub seat: usize,
    pub major: MajorImprovementId,
    pub source_cards: Vec<String>,
}

/// Registry holding all active card-provided action spaces and minor-to-major build overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardActionSpaceRegistry {
    spaces: BTreeMap<String, CardActionSpace>,
    minor_action_major_overrides: Vec<MinorActionMajorOverride>,
    /// Declarations from `CardEffect::CardActionSpace` use the ordinary typed
    /// `Space` protocol. Legacy `register_space` callers retain their existing
    /// `UseCardActionSpace` protocol. The default keeps old saves legacy-only.
    #[serde(default)]
    declared_spaces: BTreeMap<String, Space>,
}

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let current = supply.get(good);
    supply.set(good, current.saturating_add(amount));
}

impl CardActionSpaceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns true if no card action spaces are registered.
    pub fn is_empty(&self) -> bool {
        self.spaces.is_empty() && self.minor_action_major_overrides.is_empty()
    }

    /// Registers a generic card-provided action space.
    ///
    /// A `CardSet` contains each card ID at most once, so there is one played
    /// copy and one registry entry per ID. Re-registration updates the live
    /// definition without resetting round occupancy or accumulation.
    pub fn register_space(&mut self, space: CardActionSpace) {
        let card_id = space.card_id.clone();
        self.declared_spaces.remove(&card_id);
        if let Some(current) = self.spaces.get(&card_id) {
            if current.owner_seat == space.owner_seat {
                let mut updated = space;
                updated.occupied_by = current.occupied_by;
                updated.accumulated_goods = current.accumulated_goods;
                self.spaces.insert(card_id, updated);
                return;
            }
        }
        self.spaces.insert(card_id, space);
    }

    /// Registers the shared declarative payload and its typed space identity.
    #[allow(clippy::too_many_arguments)] // mirrors the CardActionSpace declaration fields
    pub fn register_card_space(
        &mut self,
        card_id: &str,
        owner_seat: usize,
        space_id: Space,
        access: SpaceAccess,
        availability: SpaceAvailability,
        non_owner_toll: Option<NonOwnerToll>,
        effect: CardSpaceEffect,
    ) {
        self.register_space(CardActionSpace {
            card_id: card_id.to_string(),
            owner_seat,
            access,
            availability,
            non_owner_toll,
            effect,
            accumulated_goods: 0,
            occupied_by: None,
        });
        self.declared_spaces.insert(card_id.to_string(), space_id);
        debug_assert_eq!(Space::from_card_action_space_id(card_id), Some(space_id));
    }

    /// Typed identity and currently registered typed spaces for engine
    /// enumeration. Registry-only legacy cards deliberately return `None`.
    pub fn space_for_card(&self, card_id: &str) -> Option<Space> {
        self.declared_spaces.get(card_id).copied()
    }

    pub fn registered_spaces(&self) -> Vec<Space> {
        self.declared_spaces
            .values()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// Registers `A039` Chapel (礼拝所):
    /// Public action space; actor gains 3 bonus points; non-owner actors must first give 1 grain to owner.
    pub fn register_a039_chapel(&mut self, owner_seat: usize) {
        // Legacy experimental A039 definitions keep the original
        // UseCardActionSpace protocol. The declarative per-card definition calls
        // `register_card_space` instead and opts into ordinary typed placement.
        self.register_space(CardActionSpace {
            card_id: "A039".to_string(),
            owner_seat,
            access: SpaceAccess::AllPlayers,
            availability: SpaceAvailability::Always,
            non_owner_toll: Some(NonOwnerToll {
                good: Good::Grain,
                amount: 1,
            }),
            effect: CardSpaceEffect::BonusPoints(3),
            accumulated_goods: 0,
            occupied_by: None,
        });
    }

    /// Registers `A162` Forest Tallyman (森の監督者):
    /// Owner-only conditional space between Forest and Clay Pit; available only when both are occupied;
    /// grants 2 clay and 3 wood.
    pub fn register_a162_forest_tallyman(&mut self, owner_seat: usize) {
        self.register_space(CardActionSpace {
            card_id: "A162".to_string(),
            owner_seat,
            access: SpaceAccess::OwnerOnly,
            availability: SpaceAvailability::BothBoardSpacesOccupied {
                first: BoardSpaceRef::Forest,
                second: BoardSpaceRef::ClayPit,
            },
            non_owner_toll: None,
            effect: CardSpaceEffect::FixedResources(A162_REWARD.to_vec()),
            accumulated_goods: 0,
            occupied_by: None,
        });
    }

    /// Registers `D116` Tree Inspector (樹木検査人):
    /// Owner-only personal accumulation space (+1 wood per round); all accumulated wood on the card
    /// is discarded to the general supply when a Quarry (stone accumulation space) is newly revealed.
    pub fn register_d116_tree_inspector(&mut self, owner_seat: usize) {
        self.register_space(CardActionSpace {
            card_id: "D116".to_string(),
            owner_seat,
            access: SpaceAccess::OwnerOnly,
            availability: SpaceAvailability::Always,
            non_owner_toll: None,
            effect: CardSpaceEffect::PersonalAccumulation {
                good: Good::Wood,
                per_round: 1,
                reset_on_quarry_reveal: true,
            },
            accumulated_goods: 0,
            occupied_by: None,
        });
    }

    /// Registers `E161` Elder Baker (パン職人の長老):
    /// Owner-only action space granting 3 grain, plus passive ability to build the Stone Oven
    /// major improvement even during a Minor Improvement action.
    pub fn register_e161_elder_baker(&mut self, owner_seat: usize) {
        self.register_space(CardActionSpace {
            card_id: "E161".to_string(),
            owner_seat,
            access: SpaceAccess::OwnerOnly,
            availability: SpaceAvailability::Always,
            non_owner_toll: None,
            effect: CardSpaceEffect::FixedResources(vec![(Good::Grain, 3)]),
            accumulated_goods: 0,
            occupied_by: None,
        });
        self.grant_major_via_minor(owner_seat, MajorImprovementId::StoneOven, "E161");
    }

    /// Grants `seat` permission to build `major` using a Minor Improvement action.
    pub fn grant_major_via_minor(
        &mut self,
        seat: usize,
        major: MajorImprovementId,
        source_card_id: &str,
    ) {
        let sources = self
            .minor_action_major_overrides
            .iter_mut()
            .find(|e| e.seat == seat && e.major == major)
            .map(|e| &mut e.source_cards);
        match sources {
            Some(sources) => {
                if !sources.iter().any(|s| s == source_card_id) {
                    sources.push(source_card_id.to_string());
                }
            }
            None => self
                .minor_action_major_overrides
                .push(MinorActionMajorOverride {
                    seat,
                    major,
                    source_cards: vec![source_card_id.to_string()],
                }),
        }
    }

    /// Returns whether `seat` may build `major` on a Minor Improvement action.
    pub fn can_build_major_via_minor(&self, seat: usize, major: MajorImprovementId) -> bool {
        self.minor_action_major_overrides
            .iter()
            .any(|e| e.seat == seat && e.major == major && !e.source_cards.is_empty())
    }

    /// Returns the card space state if registered.
    pub fn get(&self, card_id: &str) -> Option<&CardActionSpace> {
        self.spaces.get(card_id)
    }

    /// Clears the occupant of one registered card space (D051 Archway
    /// relocation vacates Archway when its person moves elsewhere).
    pub fn clear_occupied_by(&mut self, card_id: &str) {
        if let Some(space) = self.spaces.get_mut(card_id) {
            space.occupied_by = None;
        }
    }

    /// Refills all personal accumulation card spaces at the start of a round.
    pub fn refill_round_accumulations(&mut self) {
        for space in self.spaces.values_mut() {
            if let CardSpaceEffect::PersonalAccumulation { per_round, .. } = space.effect {
                space.accumulated_goods = space.accumulated_goods.saturating_add(per_round);
            }
        }
    }

    /// Clears worker occupancy on all card action spaces during the Returning Home phase.
    pub fn clear_round_occupancy(&mut self) {
        for space in self.spaces.values_mut() {
            space.occupied_by = None;
        }
    }

    /// Handles a newly revealed Quarry (stone accumulation space) event, discarding accumulated goods
    /// from any personal accumulation space configured with `reset_on_quarry_reveal = true` (`D116`).
    pub fn on_stone_accumulation_space_revealed(&mut self) -> Vec<QuarryResetOutcome> {
        let mut outcomes = Vec::new();
        for space in self.spaces.values_mut() {
            if let CardSpaceEffect::PersonalAccumulation {
                good,
                reset_on_quarry_reveal: true,
                ..
            } = space.effect
            {
                let discarded = space.accumulated_goods;
                space.accumulated_goods = 0;
                outcomes.push(QuarryResetOutcome {
                    card_id: space.card_id.clone(),
                    owner_seat: space.owner_seat,
                    good,
                    discarded_amount: discarded,
                });
            }
        }
        outcomes
    }

    fn check_access(
        space: &CardActionSpace,
        actor_seat: usize,
        board: &BoardOccupancySnapshot,
    ) -> Result<(), SpaceUseBlockReason> {
        if matches!(space.effect, CardSpaceEffect::Collector { uses: 4.. }) {
            return Err(SpaceUseBlockReason::UsesExhausted);
        }
        if let Some(by_seat) = space.occupied_by {
            return Err(SpaceUseBlockReason::AlreadyOccupied { by_seat });
        }
        if space.access == SpaceAccess::OwnerOnly && actor_seat != space.owner_seat {
            return Err(SpaceUseBlockReason::OwnerOnly {
                owner_seat: space.owner_seat,
            });
        }
        if let SpaceAvailability::BothBoardSpacesOccupied { first, second } = space.availability {
            if !board.is_occupied(first) || !board.is_occupied(second) {
                return Err(SpaceUseBlockReason::RequiredBoardSpacesUnoccupied);
            }
        }
        Ok(())
    }

    /// Checks occupancy, access and availability without requiring the toll.
    /// Enumeration and resume validation use this so an already-paid toll is
    /// not charged or checked a second time.
    pub fn can_enter_space(
        &self,
        card_id: &str,
        actor_seat: usize,
        board: &BoardOccupancySnapshot,
    ) -> Result<(), SpaceUseBlockReason> {
        let space = self
            .spaces
            .get(card_id)
            .ok_or_else(|| SpaceUseBlockReason::UnknownCardSpace(card_id.to_string()))?;
        Self::check_access(space, actor_seat, board)
    }

    /// Checks whether `actor_seat` can currently place a worker on `card_id`.
    pub fn can_use_space(
        &self,
        card_id: &str,
        actor_seat: usize,
        actor_supply: &Supply,
        board: &BoardOccupancySnapshot,
    ) -> Result<(), SpaceUseBlockReason> {
        self.can_use_space_with_choice(card_id, actor_seat, actor_supply, board, None)
    }

    /// Check an explicit exchange or require at least one affordable default.
    pub fn can_use_space_with_choice(
        &self,
        card_id: &str,
        actor_seat: usize,
        actor_supply: &Supply,
        board: &BoardOccupancySnapshot,
        choice: Option<usize>,
    ) -> Result<(), SpaceUseBlockReason> {
        self.prepare_use(card_id, actor_seat, actor_supply, board, choice)
            .map(|_| ())
    }

    /// Shared preflight for enumeration and execution. Return the fully debited
    /// supply and selected option without touching either player.
    fn prepare_use(
        &self,
        card_id: &str,
        actor_seat: usize,
        actor_supply: &Supply,
        board: &BoardOccupancySnapshot,
        choice: Option<usize>,
    ) -> Result<(Supply, Option<usize>), SpaceUseBlockReason> {
        let space = self
            .spaces
            .get(card_id)
            .ok_or_else(|| SpaceUseBlockReason::UnknownCardSpace(card_id.to_string()))?;
        Self::check_access(space, actor_seat, board)?;

        if let CardSpaceEffect::Collector { uses } = space.effect {
            let index = choice.unwrap_or_default();
            let mask = crate::cards::per_card_generated::c104::selection(uses, index)?;
            return Ok((actor_supply.clone(), Some(usize::from(mask))));
        }
        if choice.is_some() && !matches!(space.effect, CardSpaceEffect::ChoiceExchange(_)) {
            return Err(SpaceUseBlockReason::UnexpectedExchangeChoice);
        }
        let mut paid = actor_supply.clone();
        if actor_seat != space.owner_seat {
            if let Some(toll) = space.non_owner_toll {
                paid.pay(toll.good, toll.amount).map_err(|_| {
                    SpaceUseBlockReason::InsufficientToll {
                        good: toll.good,
                        required: toll.amount,
                        have: actor_supply.get(toll.good),
                    }
                })?;
            }
        }
        let CardSpaceEffect::ChoiceExchange(options) = &space.effect else {
            return Ok((paid, None));
        };
        // Each candidate starts after the toll. Repeated goods debit the same balance.
        let try_option = |index: usize| {
            let option = options
                .get(index)
                .ok_or(SpaceUseBlockReason::InvalidExchangeOption {
                    index,
                    count: options.len(),
                })?;
            let mut balance = paid.clone();
            for &(good, required) in &option.give {
                let have = balance.get(good);
                balance.pay(good, required).map_err(|_| {
                    SpaceUseBlockReason::InsufficientExchangeCost {
                        good,
                        required,
                        have,
                    }
                })?;
            }
            Ok((balance, Some(index)))
        };
        match choice {
            Some(index) => try_option(index),
            None => (0..options.len())
                .rev()
                .find_map(|i| try_option(i).ok())
                .ok_or(SpaceUseBlockReason::NoAffordableExchangeOption),
        }
    }

    /// Places a worker from `actor_seat` onto `card_id`, applying any non-owner toll and rewards.
    ///
    /// `supplies` and `bonus_points` are indexed by seat. This legacy entry
    /// point marks occupancy immediately; the typed engine path uses
    /// [`Self::resolve_space`] and marks it at the ordinary worker commit.
    pub fn use_space(
        &mut self,
        card_id: &str,
        actor_seat: usize,
        supplies: &mut [Supply],
        bonus_points: &mut [i32],
        board: &BoardOccupancySnapshot,
    ) -> Result<CardSpaceUseOutcome, SpaceUseBlockReason> {
        let outcome = self.resolve_space(card_id, actor_seat, supplies, bonus_points, board)?;
        self.spaces
            .get_mut(card_id)
            .expect("resolved space")
            .occupied_by = Some(actor_seat);
        Ok(outcome)
    }

    /// Resolves a typed card-space payment and reward without marking the
    /// worker occupied. The engine marks occupancy in the same commit as the
    /// ordinary placement history.
    pub(crate) fn resolve_space(
        &mut self,
        card_id: &str,
        actor_seat: usize,
        supplies: &mut [Supply],
        bonus_points: &mut [i32],
        board: &BoardOccupancySnapshot,
    ) -> Result<CardSpaceUseOutcome, SpaceUseBlockReason> {
        self.resolve_space_with_choice(card_id, actor_seat, supplies, bonus_points, board, None)
    }

    pub(crate) fn resolve_space_with_choice(
        &mut self,
        card_id: &str,
        actor_seat: usize,
        supplies: &mut [Supply],
        bonus_points: &mut [i32],
        board: &BoardOccupancySnapshot,
        choice: Option<usize>,
    ) -> Result<CardSpaceUseOutcome, SpaceUseBlockReason> {
        let actor_supply_ref = supplies
            .get(actor_seat)
            .ok_or_else(|| SpaceUseBlockReason::UnknownCardSpace(card_id.to_string()))?;
        let (paid, selected) =
            self.prepare_use(card_id, actor_seat, actor_supply_ref, board, choice)?;

        let space = self
            .spaces
            .get_mut(card_id)
            .ok_or_else(|| SpaceUseBlockReason::UnknownCardSpace(card_id.to_string()))?;

        let owner_seat = space.owner_seat;
        let mut toll_paid = None;

        if actor_seat != owner_seat {
            if let Some(toll) = space.non_owner_toll {
                add_good(&mut supplies[owner_seat], toll.good, toll.amount);
                toll_paid = Some((toll.good, toll.amount));
            }
        }

        supplies[actor_seat] = paid;

        let mut resources_gained = Vec::new();
        let mut owner_resources_gained = Vec::new();
        let mut bonus_points_gained = 0;

        let mut collector_mask = None;
        match &mut space.effect {
            CardSpaceEffect::Collector { uses } => {
                *uses += 1;
                collector_mask = Some(selected.expect("validated collector selection") as u16);
            }
            CardSpaceEffect::BonusPoints(pts) => {
                bonus_points[actor_seat] += *pts;
                bonus_points_gained = *pts;
            }
            CardSpaceEffect::FixedResources(grants) => {
                for &(good, amount) in grants.iter() {
                    add_good(&mut supplies[actor_seat], good, amount);
                    resources_gained.push((good, amount));
                }
            }
            CardSpaceEffect::ChoiceExchange(options) => {
                resources_gained = options[selected.expect("prepared exchange")]
                    .receive
                    .clone();
                for &(good, amount) in &resources_gained {
                    add_good(&mut supplies[actor_seat], good, amount);
                }
            }
            CardSpaceEffect::OwnerUseOrVisitorShare {
                owner_use,
                visitor_use,
                owner_share,
            } => {
                if actor_seat == owner_seat {
                    for &(good, amount) in owner_use.iter() {
                        add_good(&mut supplies[actor_seat], good, amount);
                        resources_gained.push((good, amount));
                    }
                } else {
                    for &(good, amount) in visitor_use.iter() {
                        add_good(&mut supplies[actor_seat], good, amount);
                        resources_gained.push((good, amount));
                    }
                    // The owner's share comes from the general supply, not
                    // from the visitor's goods, so it never debits the actor.
                    for &(good, amount) in owner_share.iter() {
                        add_good(&mut supplies[owner_seat], good, amount);
                        owner_resources_gained.push((good, amount));
                    }
                }
            }
            CardSpaceEffect::PersonalAccumulation { good, .. } => {
                let taken = space.accumulated_goods;
                space.accumulated_goods = 0;
                if taken > 0 {
                    add_good(&mut supplies[actor_seat], *good, taken);
                    resources_gained.push((*good, taken));
                }
            }
            CardSpaceEffect::OneEachPresentBuildingResource => {
                // Snapshot the actor's stock before granting: only types
                // already present (amount >= 1) yield one more, and the
                // freshly granted unit never re-triggers its own type.
                let present: Vec<Good> = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                    .into_iter()
                    .filter(|good| supplies[actor_seat].get(*good) >= 1)
                    .collect();
                for good in present {
                    add_good(&mut supplies[actor_seat], good, 1);
                    resources_gained.push((good, 1));
                }
            }
        }

        Ok(CardSpaceUseOutcome {
            card_id: space.card_id.clone(),
            actor_seat,
            owner_seat,
            toll_paid,
            resources_gained,
            owner_resources_gained,
            bonus_points_gained,
            collector_mask,
        })
    }

    /// Marks a resolved typed space occupied during the worker commit.
    pub(crate) fn mark_space_occupied(
        &mut self,
        card_id: &str,
        actor_seat: usize,
    ) -> Result<(), SpaceUseBlockReason> {
        let space = self
            .spaces
            .get_mut(card_id)
            .ok_or_else(|| SpaceUseBlockReason::UnknownCardSpace(card_id.to_string()))?;
        if let Some(by_seat) = space.occupied_by {
            return Err(SpaceUseBlockReason::AlreadyOccupied { by_seat });
        }
        if space.access == SpaceAccess::OwnerOnly && actor_seat != space.owner_seat {
            return Err(SpaceUseBlockReason::OwnerOnly {
                owner_seat: space.owner_seat,
            });
        }
        space.occupied_by = Some(actor_seat);
        Ok(())
    }
}

#[cfg(test)]
mod a162_live_tests {
    use crate::cards::{card_set_for_game, CardKind, CardSet};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    fn initial_hands(set: &CardSet) -> Vec<Vec<String>> {
        let mut hands = vec![vec!["A162".into()], vec!["A025".into()], vec![], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set.definitions.iter().filter(|definition| {
                definition.kind == kind && !matches!(definition.id.as_str(), "A162" | "A025")
            });
            for (seat, hand) in hands.iter_mut().enumerate() {
                let includes_fixed_card = (seat == 0 && kind == CardKind::Occupation)
                    || (seat == 1 && kind == CardKind::MinorImprovement);
                let count = if includes_fixed_card { 6 } else { 7 };
                hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        hands
    }

    #[test]
    fn a162_regular_four_player_gap_needs_both_workers_and_replays() {
        for players in [2, 3] {
            assert!(card_set_for_game(players, true)
                .definition("A162")
                .is_none());
        }
        let set = card_set_for_game(4, true);
        assert!(set.definition("A162").is_some());
        let hands = initial_hands(&set);
        let config = Config {
            players: 4,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        let action = |space| Action {
            space,
            detail: Detail::None,
        };
        let gap = Space::ForestClayGap;
        assert!(!game.available_spaces().contains(&gap));
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A162".into(),
            },
        })
        .unwrap();
        game.apply(action(Space::Forest)).unwrap();
        let mut one = game.clone();
        one.apply(action(Space::DayLaborer)).unwrap();
        one.apply(action(Space::ReedBank)).unwrap();
        assert_eq!(one.public.active_player, 0);
        assert!(!one.available_spaces().contains(&gap));
        let before = one.save_json().unwrap();
        assert!(one.apply(action(gap)).is_err());
        assert_eq!(one.save_json().unwrap(), before);

        game.apply(action(Space::ClayPit)).unwrap();
        assert_eq!(game.public.active_player, 3);
        assert!(!game.available_spaces().contains(&gap));
        assert!(game.apply(action(gap)).is_err());
        game.apply(action(Space::ReedBank)).unwrap();
        assert_eq!(game.public.active_player, 0);
        assert!(game.available_spaces().contains(&gap));
        assert!(game.legal_spaces().contains(&gap));
        let mut blocked = game.clone();
        crate::worker_relocation::retrieve_worker_mid_round(
            &mut blocked.public,
            1,
            Space::Forest,
            crate::worker_relocation::ReturnHomeSpacePolicy::KeepBlocked,
        )
        .unwrap();
        assert!(blocked.public.used.contains(&Space::Forest));
        assert!(!blocked.available_spaces().contains(&gap));
        let saved = game.save_json().unwrap();
        game = Game::load_json(&saved).unwrap();
        let before = game.public.players[0].supply.clone();
        let pile = |g: &Game, space| g.public.accumulations.get(&space).copied();
        let forest = pile(&game, Space::Forest);
        let clay_pit = pile(&game, Space::ClayPit);
        game.apply(action(gap)).unwrap();
        assert_eq!(game.public.players[0].supply.wood, before.wood + 3);
        assert_eq!(game.public.players[0].supply.clay, before.clay + 2);
        assert_eq!(pile(&game, Space::Forest), forest);
        assert_eq!(pile(&game, Space::ClayPit), clay_pit);
        assert_eq!(game.public.space_occupant_owner[&gap], 0);
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(!game.available_spaces().contains(&gap));
        assert_eq!(game.public.active_player, 1);
        game.validate()
            .expect("the occupied gap remains structurally valid on another turn");
        let mut wrong_owner = game.clone();
        wrong_owner.public.space_occupant_owner.insert(gap, 1);
        assert!(wrong_owner
            .validate()
            .unwrap_err()
            .contains("Forest Tallyman"));
        let mut forest_moved = game.public.clone();
        forest_moved.used.remove(&Space::Forest);
        assert!(super::a162_gap_history_is_valid(&forest_moved));
        let reopened = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(reopened.public, game.public);
        let replay = Game::replay_with_setup_and_start_player(
            config,
            set,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, game.public);
        for space in [Space::DayLaborer, Space::Fishing, Space::Grove] {
            game.apply(action(space)).unwrap();
        }
        assert_eq!(game.public.round, 2);
        assert!(!game.public.used.contains(&gap));
        assert!(!game.available_spaces().contains(&gap));
    }

    #[test]
    fn a162_gap_can_be_shared_once_by_bassinet_and_replayed() {
        let set = card_set_for_game(4, true);
        let hands = initial_hands(&set);
        let config = Config {
            players: 4,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        let plain = |space| Action {
            space,
            detail: Detail::None,
        };
        let gap = Space::ForestClayGap;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A162".into(),
            },
        })
        .unwrap();
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::Fishing,
            Space::Grove,
            Space::ReedBank,
            Space::DayLaborer,
            Space::Hollow,
        ] {
            game.apply(plain(space)).unwrap();
        }
        assert_eq!((game.public.round, game.public.active_player), (2, 0));
        game.apply(plain(Space::Forest)).unwrap();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A025".into(),
            },
        })
        .unwrap();
        for space in [
            Space::ClayPit,
            Space::Fishing,
            Space::Grove,
            Space::ReedBank,
            Space::DayLaborer,
            Space::Hollow,
        ] {
            game.apply(plain(space)).unwrap();
        }
        assert_eq!((game.public.round, game.public.active_player), (3, 1));
        for space in [Space::Forest, Space::ClayPit, Space::Fishing] {
            game.apply(plain(space)).unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        game.apply(plain(gap)).unwrap();
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.public.first_non_accum_space_used, Some(gap));
        let mut stale = game.clone();
        stale.public.first_non_accum_space_used = None;
        let stale_save = stale.save_json().unwrap();
        let Err(error) = Game::load_json(&stale_save) else {
            panic!("the stale gap state must not load");
        };
        assert!(error.contains("saved Forest Tallyman state"), "{error}");
        assert!(game.available_spaces().contains(&gap));
        assert!(game.legal_spaces().contains(&gap));
        let before = game.public.players[1].supply.clone();
        game.apply(plain(gap)).unwrap();
        assert_eq!(game.public.players[1].supply.wood, before.wood + 3);
        assert_eq!(game.public.players[1].supply.clay, before.clay + 2);
        assert!(game.public.players[1].bassinet_first_occupied_used);
        assert_eq!(game.public.space_occupants[&gap], 2);
        assert_eq!(game.public.space_occupant_owner[&gap], 0);
        game.validate().unwrap();
        assert!(!game.legal_spaces().contains(&gap));
        assert!(game.apply(plain(gap)).is_err());
        let mut tampered = game.clone();
        tampered.public.players[1].bassinet_first_occupied_used = false;
        assert!(tampered.validate().is_err());
        let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            config,
            set,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(restored.public, game.public);
        assert_eq!(replay.public, game.public);
        assert_eq!(replay.state_hash(), game.state_hash());
    }
}

#[cfg(test)]
mod exchange_tests {
    use super::*;
    #[test]
    fn toll_and_cost_share_the_pre_reward_balance() {
        let mut registry = CardActionSpaceRegistry::new();
        registry.register_card_space(
            "B042",
            0,
            Space::ForestInn,
            SpaceAccess::AllPlayers,
            SpaceAvailability::Always,
            Some(NonOwnerToll {
                good: Good::Wood,
                amount: 1,
            }),
            CardSpaceEffect::ChoiceExchange(vec![CardSpaceExchangeOption {
                give: vec![(Good::Wood, 5)],
                receive: vec![(Good::Wood, 8)],
            }]),
        );
        let board = BoardOccupancySnapshot::default();
        let mut supplies = [
            Supply::default(),
            Supply {
                wood: 5,
                ..Default::default()
            },
        ];
        let mut points = [0; 2];
        assert_eq!(
            registry.can_use_space("B042", 1, &supplies[1], &board),
            Err(SpaceUseBlockReason::NoAffordableExchangeOption)
        );
        assert_eq!(
            registry
                .resolve_space_with_choice("B042", 1, &mut supplies, &mut points, &board, Some(0))
                .unwrap_err(),
            SpaceUseBlockReason::InsufficientExchangeCost {
                good: Good::Wood,
                required: 5,
                have: 4
            }
        );
        assert_eq!((supplies[0].wood, supplies[1].wood), (0, 5));
        assert_eq!(registry.get("B042").unwrap().occupied_by, None);
        supplies[1].wood = 6;
        let result = registry
            .use_space("B042", 1, &mut supplies, &mut points, &board)
            .unwrap();
        assert_eq!(result.resources_gained, vec![(Good::Wood, 8)]);
        assert_eq!((supplies[0].wood, supplies[1].wood), (1, 8));
    }
    #[test]
    fn chapel_rejects_exchange_before_payment() {
        let mut registry = CardActionSpaceRegistry::new();
        registry.register_a039_chapel(0);
        let mut supplies = [
            Supply::default(),
            Supply {
                grain: 1,
                ..Default::default()
            },
        ];
        let mut points = [0; 2];
        assert_eq!(
            registry
                .resolve_space_with_choice(
                    "A039",
                    1,
                    &mut supplies,
                    &mut points,
                    &Default::default(),
                    Some(0)
                )
                .unwrap_err(),
            SpaceUseBlockReason::UnexpectedExchangeChoice
        );
        assert_eq!(
            (supplies[0].grain, supplies[1].grain, points),
            (0, 1, [0; 2])
        );
    }
}
