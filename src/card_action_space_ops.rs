//! Card-as-action-space and dynamic conditional action-space foundation (`A039`, `A162`, `D116`, `E161`).
//!
//! Provides a reusable registry for played cards that act as action spaces (public or owner-only,
//! fixed-reward or personal accumulation spaces, and conditionally enabled spaces) plus the
//! passive `allow_major_via_minor` rule required by `E161` (Elder Baker).

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

/// Reward granted when a worker uses a card-provided action space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardSpaceEffect {
    /// Grant fixed bonus points to the actor (`A039`).
    BonusPoints(i32),
    /// Grant fixed resources to the actor (`A162`, `E161`).
    FixedResources(Vec<(Good, u32)>),
    /// Personal accumulation space that refills `per_round` of `good` each round and
    /// optionally resets to 0 when a Quarry (stone accumulation space) is newly revealed (`D116`).
    PersonalAccumulation {
        good: Good,
        per_round: u32,
        reset_on_quarry_reveal: bool,
    },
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
}

/// Outcome returned when a worker successfully uses a card action space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSpaceUseOutcome {
    pub card_id: String,
    pub actor_seat: usize,
    pub owner_seat: usize,
    pub toll_paid: Option<(Good, u32)>,
    pub resources_gained: Vec<(Good, u32)>,
    pub bonus_points_gained: i32,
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
    pub fn register_space(&mut self, space: CardActionSpace) {
        self.spaces.insert(space.card_id.clone(), space);
    }

    /// Registers `A039` Chapel (礼拝所):
    /// Public action space; actor gains 3 bonus points; non-owner actors must first give 1 grain to owner.
    pub fn register_a039_chapel(&mut self, owner_seat: usize) {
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
            effect: CardSpaceEffect::FixedResources(vec![(Good::Clay, 2), (Good::Wood, 3)]),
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

    /// Checks whether `actor_seat` can currently place a worker on `card_id`.
    pub fn can_use_space(
        &self,
        card_id: &str,
        actor_seat: usize,
        actor_supply: &Supply,
        board: &BoardOccupancySnapshot,
    ) -> Result<(), SpaceUseBlockReason> {
        let space = self
            .spaces
            .get(card_id)
            .ok_or_else(|| SpaceUseBlockReason::UnknownCardSpace(card_id.to_string()))?;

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

        if actor_seat != space.owner_seat {
            if let Some(toll) = space.non_owner_toll {
                let have = actor_supply.get(toll.good);
                if have < toll.amount {
                    return Err(SpaceUseBlockReason::InsufficientToll {
                        good: toll.good,
                        required: toll.amount,
                        have,
                    });
                }
            }
        }

        Ok(())
    }

    /// Places a worker from `actor_seat` onto `card_id`, applying any non-owner toll and rewards.
    ///
    /// `supplies` and `bonus_points` are indexed by seat.
    pub fn use_space(
        &mut self,
        card_id: &str,
        actor_seat: usize,
        supplies: &mut [Supply],
        bonus_points: &mut [i32],
        board: &BoardOccupancySnapshot,
    ) -> Result<CardSpaceUseOutcome, SpaceUseBlockReason> {
        let actor_supply_ref = supplies
            .get(actor_seat)
            .ok_or_else(|| SpaceUseBlockReason::UnknownCardSpace(card_id.to_string()))?;
        self.can_use_space(card_id, actor_seat, actor_supply_ref, board)?;

        let space = self
            .spaces
            .get_mut(card_id)
            .ok_or_else(|| SpaceUseBlockReason::UnknownCardSpace(card_id.to_string()))?;

        let owner_seat = space.owner_seat;
        let mut toll_paid = None;

        if actor_seat != owner_seat {
            if let Some(toll) = space.non_owner_toll {
                supplies[actor_seat]
                    .pay(toll.good, toll.amount)
                    .map_err(|_| SpaceUseBlockReason::InsufficientToll {
                        good: toll.good,
                        required: toll.amount,
                        have: supplies[actor_seat].get(toll.good),
                    })?;
                add_good(&mut supplies[owner_seat], toll.good, toll.amount);
                toll_paid = Some((toll.good, toll.amount));
            }
        }

        space.occupied_by = Some(actor_seat);

        let mut resources_gained = Vec::new();
        let mut bonus_points_gained = 0;

        match &space.effect {
            CardSpaceEffect::BonusPoints(pts) => {
                bonus_points[actor_seat] += *pts;
                bonus_points_gained = *pts;
            }
            CardSpaceEffect::FixedResources(grants) => {
                for &(good, amount) in grants {
                    add_good(&mut supplies[actor_seat], good, amount);
                    resources_gained.push((good, amount));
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
        }

        Ok(CardSpaceUseOutcome {
            card_id: space.card_id.clone(),
            actor_seat,
            owner_seat,
            toll_paid,
            resources_gained,
            bonus_points_gained,
        })
    }
}
