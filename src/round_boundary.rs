//! Round-boundary optional choice & action-grant channel (Issue #712).
//!
//! Unifies the pre-work round-boundary lifecycle and separates it cleanly from
//! the returning-home / round-end lifecycle (`ReturningHome`, `RoundEnd`):
//!
//! 1. [`RoundBoundaryStage::BeforeRoundStart`]: before round-start distributions
//!    (e.g. `E102` optional choice before round start, `C111` pre-distribution check).
//! 2. [`RoundBoundaryStage::PrepPhaseStart`]: preparation phase start (round card
//!    reveal & accumulation refill).
//! 3. [`RoundBoundaryStage::AfterRoundCardReveal`]: immediately after the round
//!    card is revealed and before work begins (canonical firing point for `B070`).
//! 4. [`RoundBoundaryStage::WorkPhaseStart`]: after preparation ends, as the work
//!    phase opens before the first worker placement (`A096`, `B089`, `B110`, `C103`).
//!
//! Every optional choice or action grant at a round boundary flows through
//! [`RoundBoundaryQueue`] and suspends via `PendingDecision` +
//! `Continuation::RoundBoundary(Box<RoundBoundaryContinuation>)`, preserving
//! deterministic clockwise seat order, played-card order, decline handling,
//! serde save/restore, and `LOG_VERSION=5` `state_hash` compatibility.

mod acquirer;
pub(crate) mod fence_master;
pub use acquirer::Purchase as AcquirerPurchase;

use serde::{Deserialize, Serialize};

use crate::model::{Animal, Game, Good, Player, Space, Supply};
use crate::pending::{Continuation, PendingDecision, PendingKind, Transition};

/// The free, optional round-start plow of a reserved field tile: A019
/// 手押し鋤 (Issue #2723) and B020 鎖状農具 (Issue #2610). The owner picks a
/// legal farm cell or declines, and the reservation is consumed once either
/// way. The card ids are explicit on purpose: another card with the same
/// payload and action does not inherit this offer or its headless default.
pub(crate) fn is_free_plow_reservation(entry: &crate::model::RoundSpaceDelivery) -> bool {
    use crate::model::{RoundSpaceAction, RoundSpacePayload};
    matches!(entry.card_id.as_str(), "A019" | "B020")
        && matches!(entry.payload, RoundSpacePayload::FieldTile)
        && matches!(entry.action, Some(RoundSpaceAction::Plow { food_cost: 0 }))
}

/// A reservation with a typed Web form. Do not generalize this to all
/// round-space capabilities: an unsupported choice must not be published
/// from an ordinary dealt card.
pub(crate) fn live_web_round_space_entry(pending: &PendingDecision) -> Option<usize> {
    use crate::model::{Good, House, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};
    let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
        return None;
    };
    entries.iter().position(|entry| {
        // The free plow choice keeps the boundary paused so the owner can
        // pick the cell or decline. The web CPU path resolves this shape
        // separately: a free placement is accepted, not declined (D091's paid
        // plow declines).
        if is_free_plow_reservation(entry) {
            return true;
        }
        let Some(action) = &entry.action else {
            return false;
        };
        match (entry.card_id.as_str(), &entry.payload, action) {
            (
                "D069",
                RoundSpacePayload::Good {
                    good: Good::Vegetable,
                    amount: 1,
                },
                RoundSpaceAction::BuyPayload { food_cost: 1 },
            ) => true,
            ("D091", RoundSpacePayload::FieldTile, RoundSpaceAction::Plow { food_cost: 1 }) => true,
            // A090 鋤職人: the stone-house round-start paid plow shares the
            // D091 owner-choice shape, so the Web keeps its pending live.
            ("A090", RoundSpacePayload::FieldTile, RoundSpaceAction::Plow { food_cost: 1 }) => true,
            (
                "B014",
                RoundSpacePayload::Room,
                RoundSpaceAction::BuildRoom {
                    required_house: Some(House::Stone),
                },
            ) => true,
            ("A089", RoundSpacePayload::Stable, RoundSpaceAction::BuildStable) => true,
            (
                "E028" | "E096",
                RoundSpacePayload::Marker,
                RoundSpaceAction::ChooseAction { options },
            ) => options.as_slice() == [RoundSpaceGrantedAction::FreeOccupation],
            ("B097", RoundSpacePayload::Marker, RoundSpaceAction::ChooseAction { options }) => {
                !options.is_empty()
                    && options.iter().all(|o| {
                        matches!(
                            o,
                            RoundSpaceGrantedAction::FreeOccupation
                                | RoundSpaceGrantedAction::MinorImprovement
                        )
                    })
            }
            (
                "A096" | "E152",
                RoundSpacePayload::Marker,
                RoundSpaceAction::ChooseAction { options },
            )
            | (
                "B096",
                RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1,
                },
                RoundSpaceAction::ChooseAction { options },
            ) => options.as_slice() == [RoundSpaceGrantedAction::MinorImprovement],
            (
                "B093",
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                },
                RoundSpaceAction::ChooseAction { options },
            ) => {
                options.as_slice() == [RoundSpaceGrantedAction::Sow, RoundSpaceGrantedAction::Fence]
            }
            _ => false,
        }
    })
}

/// Native C125 night placement is a round-opening offer, not a worker turn.
pub(crate) fn is_c125_night_placement(pending: &PendingDecision) -> bool {
    matches!(&pending.kind,PendingKind::BeforeWorkPhaseWorkerPlacement {source_card,..} if source_card=="C125")
}

/// C124 石材輸入業者 (Stone Importer): the breeding-phase optional purchase
/// (`HarvestDecisionWindow` with the `breeding_buy` follow-up) is a human
/// choice the Web renders during the staged breeding step, so the round
/// boundary must keep it live instead of auto-declining it.
pub(crate) fn is_breeding_optional_buy_offer(pending: &PendingDecision) -> bool {
    matches!(
        &pending.kind,
        PendingKind::HarvestDecisionWindow(payload)
            if payload.offer.stage
                == crate::harvest_window_and_adjacency::HarvestSubStage::BreedingPhase
                && matches!(
                    &payload.offer.follow_up,
                    Some(
                        crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(action)
                    ) if action == "breeding_buy"
                )
    )
}
pub(crate) fn keep_live_web_round_boundary(pending: &PendingDecision) -> bool {
    opening_offer(pending).is_some()
        || live_web_round_space_entry(pending).is_some()
        || is_c125_night_placement(pending)
        || (pending.player == 0 && pending.c167_cattle_buyer_offer().is_some())
        || matches!(
            &pending.kind,
            PendingKind::Custom { payload, .. }
                if matches!(
                    payload.get("type").and_then(serde_json::Value::as_str),
                    Some("a076_work_phase_start_exchange" | "c103_round_start_exchange")
                )
        ) && (pending.player == 0
            || !matches!(
                &pending.kind,
                PendingKind::Custom { payload, .. }
                    if payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("c103_round_start_exchange")
            ))
}

/// Context type tag stored in `PendingDecision::context["type"]`.
pub const ROUND_BOUNDARY_OFFER_CONTEXT_TYPE: &str = "round_boundary_offer";

/// Ordered lifecycle stages across the start-of-round boundary.
///
/// Explicitly excludes `ReturningHome` and `RoundEnd`, which belong to the
/// returning-home lifecycle rather than the round-start boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundBoundaryStage {
    /// Before round-start distributions (delayed well, card income).
    BeforeRoundStart,
    /// Preparation phase opening (round card reveal & accumulation refill).
    PrepPhaseStart,
    /// Immediately after the round card is revealed, before work starts (`B070`).
    AfterRoundCardReveal,
    /// Work phase opening, before the first worker placement (`A096`, `B089`, `B110`, `C103`).
    WorkPhaseStart,
}

impl RoundBoundaryStage {
    /// Canonical stage sequence for a round boundary.
    pub const ALL: [Self; 4] = [
        Self::BeforeRoundStart,
        Self::PrepPhaseStart,
        Self::AfterRoundCardReveal,
        Self::WorkPhaseStart,
    ];

    /// Returns the next stage in the round-boundary lifecycle, or `None` after
    /// `WorkPhaseStart`.
    pub fn next(self) -> Option<Self> {
        match self {
            Self::BeforeRoundStart => Some(Self::PrepPhaseStart),
            Self::PrepPhaseStart => Some(Self::AfterRoundCardReveal),
            Self::AfterRoundCardReveal => Some(Self::WorkPhaseStart),
            Self::WorkPhaseStart => None,
        }
    }

    /// Returns the ordinal index (`0..=3`) for deterministic sorting.
    pub fn ordinal(self) -> u8 {
        match self {
            Self::BeforeRoundStart => 0,
            Self::PrepPhaseStart => 1,
            Self::AfterRoundCardReveal => 2,
            Self::WorkPhaseStart => 3,
        }
    }

    /// Confirms this stage belongs to the start-of-round boundary (never
    /// `ReturningHome` or `RoundEnd`).
    pub fn is_round_start_boundary(self) -> bool {
        true
    }
}

/// Resource delta used for round-boundary costs and grants.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceBundle {
    #[serde(default)]
    pub wood: u32,
    #[serde(default)]
    pub clay: u32,
    #[serde(default)]
    pub reed: u32,
    #[serde(default)]
    pub stone: u32,
    #[serde(default)]
    pub food: u32,
    #[serde(default)]
    pub grain: u32,
    #[serde(default)]
    pub vegetable: u32,
}

impl ResourceBundle {
    /// Returns `true` if `supply` has at least every resource in this bundle.
    pub fn can_afford(&self, supply: &Supply) -> bool {
        supply.wood >= self.wood
            && supply.clay >= self.clay
            && supply.reed >= self.reed
            && supply.stone >= self.stone
            && supply.food >= self.food
            && supply.grain >= self.grain
            && supply.vegetable >= self.vegetable
    }

    /// Deducts this bundle from `supply`, returning an error if unaffordable.
    pub fn deduct_from(&self, supply: &mut Supply) -> Result<(), String> {
        if !self.can_afford(supply) {
            return Err("insufficient resources for round-boundary payment".to_string());
        }
        supply.wood -= self.wood;
        supply.clay -= self.clay;
        supply.reed -= self.reed;
        supply.stone -= self.stone;
        supply.food -= self.food;
        supply.grain -= self.grain;
        supply.vegetable -= self.vegetable;
        Ok(())
    }

    /// Grants this bundle to `supply` with overflow checking.
    pub fn grant_to(&self, supply: &mut Supply) -> Result<(), String> {
        for (good, amount, overflow) in [
            (Good::Wood, self.wood, "wood overflow"),
            (Good::Clay, self.clay, "clay overflow"),
            (Good::Reed, self.reed, "reed overflow"),
            (Good::Stone, self.stone, "stone overflow"),
            (Good::Food, self.food, "food overflow"),
            (Good::Grain, self.grain, "grain overflow"),
            (Good::Vegetable, self.vegetable, "vegetable overflow"),
        ] {
            let next = supply.get(good).checked_add(amount).ok_or(overflow)?;
            supply.set(good, next);
        }
        Ok(())
    }
}

/// Animal species selectable through a round-boundary optional animal choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundBoundaryAnimal {
    Sheep,
    Boar,
    Cattle,
}

/// One selectable option in [`RoundBoundaryOfferKind::OptionalAnimalChoice`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalChoiceOption {
    pub animal: RoundBoundaryAnimal,
    pub count: u32,
    #[serde(default)]
    pub cost: ResourceBundle,
}

/// One selectable accumulation space of
/// [`RoundBoundaryOfferKind::AccumulationTake`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccumulationTakeOption {
    pub space: Space,
    pub good: Good,
    pub amount: u32,
}

/// Supported round-boundary optional choice and action-grant channels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RoundBoundaryOfferKind {
    /// Pay `cost` to receive `gain` (e.g. `B089`).
    OptionalPayForGain {
        cost: ResourceBundle,
        gain: ResourceBundle,
    },
    /// Choose one of `options` for an animal gain (e.g. `C103`, `E102`).
    OptionalAnimalChoice {
        options: Vec<AnimalChoiceOption>,
    },
    /// Accept or decline a granted action at the round boundary (e.g. `A096`, `B110`).
    OptionalActionGrant {
        action_tag: String,
        #[serde(default)]
        cost: ResourceBundle,
        #[serde(default)]
        free_action: bool,
    },
    FenceMaster {
        options: Vec<(u32, u32)>,
    },
    AcquirerPurchase {
        cost: u32,
        options: Vec<AcquirerPurchase>,
    },
    /// Optional resource exchange at a round boundary (e.g. `B070`).
    OptionalExchange {
        give: ResourceBundle,
        receive: ResourceBundle,
    },
    /// B089 馬手 (Groom): build one stable for `wood_cost` at any offered
    /// free stable site.
    StoneHouseStable {
        cells: Vec<usize>,
        wood_cost: u32,
    },
    /// B081 手引き車 (Handcart): take the offered resource from one
    /// qualifying accumulation space.
    AccumulationTake {
        options: Vec<AccumulationTakeOption>,
    },
    /// Choose one resource bundle to gain (e.g. `B114`: 1 grain or 1 vegetable).
    ResourceChoice {
        options: Vec<ResourceBundle>,
    },
    /// E162: a live choice of one food movement and one missing resource.
    Entrepreneur,
    /// B135: exchange one of the owner's animals plus grain and vegetable.
    NutritionExpert {
        animals: Vec<Animal>,
    },
}

/// A queued round-boundary offer awaiting a player decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundBoundaryOffer {
    pub stage: RoundBoundaryStage,
    pub player: usize,
    pub card_id: String,
    /// Order in which the owning player played this card (deterministic tie-breaker).
    pub played_order: usize,
    pub kind: RoundBoundaryOfferKind,
    /// Whether declining the offer is permitted.
    #[serde(default = "default_true")]
    pub optional: bool,
}

fn default_true() -> bool {
    true
}

/// Player's resolution choice for a [`RoundBoundaryOffer`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "choice", rename_all = "snake_case")]
pub enum RoundBoundaryResolution {
    Decline,
    AcceptPayForGain,
    AcceptAnimalChoice {
        option_index: usize,
    },
    AcceptActionGrant,
    AcceptExchange,
    /// E088 柵作りの達人: pay the printed `wood` tier for the printed number of
    /// fences. `detail` is the canonical Build Fences layout the owner chose
    /// (`Detail::Fence` / `Detail::FenceDetailed`); the engine validates it and
    /// records its exact regions/occupancy as the round-start receipt. A
    /// missing detail keeps the deterministic first legal layout of the tier
    /// for the headless/CPU path and for legacy tier-only receipts.
    BuildFences {
        wood: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<crate::engine::Detail>,
    },
    AcceptAcquirerPurchase {
        purchase: AcquirerPurchase,
    },
    BuildStoneHouseStable {
        cell: usize,
    },
    AcceptAccumulationTake {
        space: Space,
    },
    AcceptResourceChoice {
        option_index: usize,
    },
    AcceptEntrepreneur {
        deposit: bool,
        good: Option<Good>,
    },
}

/// Outcome record produced when a round-boundary offer is resolved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundBoundaryResolutionRecord {
    pub stage: RoundBoundaryStage,
    pub player: usize,
    pub card_id: String,
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_animal: Option<RoundBoundaryAnimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granted_action_tag: Option<String>,
}

/// Deterministic queue for round-boundary offers across players and stages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundBoundaryQueue {
    pub offers: Vec<RoundBoundaryOffer>,
}

impl RoundBoundaryQueue {
    /// Creates an empty queue.
    pub fn new() -> Self {
        Self { offers: Vec::new() }
    }

    /// Enqueues an offer.
    pub fn enqueue(&mut self, offer: RoundBoundaryOffer) {
        self.offers.push(offer);
    }

    /// Sorts queued offers deterministically by:
    /// 1. [`RoundBoundaryStage`] ordinal,
    /// 2. clockwise seat distance from `start_player`,
    /// 3. `played_order`,
    /// 4. `card_id` lexicographic tie-breaker.
    pub fn sort_clockwise_and_card_order(&mut self, start_player: usize, num_players: usize) {
        let count = num_players.max(1);
        let anchor = start_player % count;
        self.offers.sort_by(|a, b| {
            let seat_a = (a.player % count + count - anchor) % count;
            let seat_b = (b.player % count + count - anchor) % count;
            a.stage
                .ordinal()
                .cmp(&b.stage.ordinal())
                .then_with(|| seat_a.cmp(&seat_b))
                .then_with(|| a.played_order.cmp(&b.played_order))
                .then_with(|| a.card_id.cmp(&b.card_id))
        });
    }

    /// Pops the next offer in queue order.
    pub fn pop_next(&mut self) -> Option<RoundBoundaryOffer> {
        if self.offers.is_empty() {
            None
        } else {
            Some(self.offers.remove(0))
        }
    }

    /// Returns `true` when no offers remain.
    pub fn is_empty(&self) -> bool {
        self.offers.is_empty()
    }
}

/// Resumable continuation stored inside `Continuation::RoundBoundary(Box<...>)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundBoundaryContinuation {
    pub round: u8,
    pub current_stage: RoundBoundaryStage,
    pub remaining: Vec<RoundBoundaryOffer>,
    #[serde(default)]
    pub next_decision_id: u64,
}

/// Canonical timing specification for an Issue #712 round-boundary card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundBoundaryCardTiming {
    pub card_id: &'static str,
    pub stage: RoundBoundaryStage,
    pub channel: &'static str,
}

/// Canonical firing-point & channel registry for the Issue #712 target cards.
pub const ROUND_BOUNDARY_CARD_TIMINGS: &[RoundBoundaryCardTiming] = &[
    RoundBoundaryCardTiming {
        card_id: "E102",
        stage: RoundBoundaryStage::BeforeRoundStart,
        channel: "optional_animal_choice",
    },
    RoundBoundaryCardTiming {
        card_id: "B070",
        stage: RoundBoundaryStage::AfterRoundCardReveal,
        channel: "optional_exchange",
    },
    RoundBoundaryCardTiming {
        card_id: "C103",
        stage: RoundBoundaryStage::WorkPhaseStart,
        channel: "optional_animal_choice",
    },
    RoundBoundaryCardTiming {
        card_id: "B089",
        stage: RoundBoundaryStage::WorkPhaseStart,
        channel: "optional_pay_for_gain",
    },
    RoundBoundaryCardTiming {
        card_id: "A096",
        stage: RoundBoundaryStage::WorkPhaseStart,
        channel: "optional_action_grant",
    },
    RoundBoundaryCardTiming {
        card_id: "B110",
        stage: RoundBoundaryStage::WorkPhaseStart,
        channel: "optional_action_grant",
    },
];

/// Looks up the canonical round-boundary firing point for a card ID.
pub fn round_boundary_timing_for(card_id: &str) -> Option<RoundBoundaryCardTiming> {
    ROUND_BOUNDARY_CARD_TIMINGS
        .iter()
        .copied()
        .find(|entry| entry.card_id == card_id)
}

/// Collect payable E102 choices while the round is opening, before work and
/// delayed benefits. This does not commit any purchase.
pub(crate) fn start_opening_offers(
    game: &mut Game,
    planned: &[usize],
) -> Result<Transition, String> {
    let mut queue = RoundBoundaryQueue::new();
    fence_master::enqueue(game, planned, &mut queue);
    // B135 uses the existing opening queue. Payability and species are
    // refreshed at the front, since another opening offer may change them.
    if game.config.players >= 3
        && game.card_set.definition("B135").is_some_and(|card| {
            card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    crate::cards::CardEffect::StartRoundExchangeForFoodAndPoints {
                        give_animal: true,
                        give_grain: 1,
                        give_vegetable: 1,
                        receive_food: 5,
                        receive_points: 2,
                    }
                )
            })
        })
    {
        for player in &game.public.players {
            let Some(played_order) = player.played_cards.iter().position(|id| id == "B135") else {
                continue;
            };
            queue.enqueue(RoundBoundaryOffer {
                stage: RoundBoundaryStage::BeforeRoundStart,
                player: player.id,
                card_id: "B135".into(),
                played_order,
                kind: RoundBoundaryOfferKind::NutritionExpert { animals: vec![] },
                optional: true,
            });
        }
    }
    // C143 石買い付け人 (Stone Buyer): once per round, from the round after
    // the card was played, the owner may pay 2 food for 1 stone. The round
    // boundary queues the choice so the printed "may" is not forced.
    for player in &game.public.players {
        let Some(played_order) = player.played_cards.iter().position(|id| id == "C143") else {
            continue;
        };
        if player.supply.get(Good::Food) < 2
            || game.public.card_uses.get("C143").copied().unwrap_or(0) > 0
        {
            continue;
        }
        queue.enqueue(RoundBoundaryOffer {
            stage: RoundBoundaryStage::BeforeRoundStart,
            player: player.id,
            card_id: "C143".into(),
            played_order,
            kind: RoundBoundaryOfferKind::OptionalExchange {
                give: ResourceBundle {
                    food: 2,
                    ..ResourceBundle::default()
                },
                receive: ResourceBundle {
                    stone: 1,
                    ..ResourceBundle::default()
                },
            },
            optional: true,
        });
    }
    // E162: defer both the food movement and the resource selection to the
    // existing opening decision channel. Build the choices from live state
    // when this offer reaches the front (other opening effects may spend food).
    if game.card_set.definition("E162").is_some_and(|card| {
        card.effects.iter().any(|effect| {
            matches!(
                effect,
                crate::cards::CardEffect::StartRoundCardChoice {
                    food_move_amount: 1,
                    food_discard_amount: 1
                }
            )
        })
    }) {
        for player in &game.public.players {
            let Some(played_order) = player.played_cards.iter().position(|id| id == "E162") else {
                continue;
            };
            if player.supply.food == 0 && entrepreneur_food(game, player.id) == 0 {
                continue;
            }
            queue.enqueue(RoundBoundaryOffer {
                stage: RoundBoundaryStage::BeforeRoundStart,
                player: player.id,
                card_id: "E162".into(),
                played_order,
                kind: RoundBoundaryOfferKind::Entrepreneur,
                optional: true,
            });
        }
    }
    // E126: a mandatory choice, using the same resumable opening channel as B114.
    if let Some(card) = game.card_set.definition("E126") {
        if let Some(options) = card.effects.iter().find_map(|effect| match effect {
            crate::cards::CardEffect::StartRoundChooseGainIfStoneHouse { options } => Some(options),
            _ => None,
        }) {
            let bundles: Vec<_> = options
                .iter()
                .map(|&(good, amount)| {
                    let mut bundle = ResourceBundle::default();
                    match good {
                        Good::Wood => bundle.wood = amount,
                        Good::Clay => bundle.clay = amount,
                        Good::Reed => bundle.reed = amount,
                        Good::Stone => bundle.stone = amount,
                        _ => return Err("E126 requires building resources".to_string()),
                    }
                    Ok(bundle)
                })
                .collect::<Result<_, _>>()?;
            for player in &game.public.players {
                if player.house != crate::model::House::Stone {
                    continue;
                }
                let Some(played_order) = player.played_cards.iter().position(|id| id == "E126")
                else {
                    continue;
                };
                queue.enqueue(RoundBoundaryOffer {
                    stage: RoundBoundaryStage::BeforeRoundStart,
                    player: player.id,
                    card_id: "E126".into(),
                    played_order,
                    kind: RoundBoundaryOfferKind::ResourceChoice {
                        options: bundles.clone(),
                    },
                    optional: false,
                });
            }
        }
    }
    // B114 子なし (Childless): each round start with exactly 2 family and 3+
    // rooms, choose 1 grain or 1 vegetable.
    for player in &game.public.players {
        let Some(played_order) = player.played_cards.iter().position(|id| id == "B114") else {
            continue;
        };
        if player.family != 2 || player.rooms() < 3 {
            continue;
        }
        queue.enqueue(RoundBoundaryOffer {
            stage: RoundBoundaryStage::BeforeRoundStart,
            player: player.id,
            card_id: "B114".into(),
            played_order,
            kind: RoundBoundaryOfferKind::ResourceChoice {
                options: vec![
                    ResourceBundle {
                        grain: 1,
                        ..ResourceBundle::default()
                    },
                    ResourceBundle {
                        vegetable: 1,
                        ..ResourceBundle::default()
                    },
                ],
            },
            optional: false,
        });
    }
    // B070 新規購入 (New Purchase): at the start of every harvest round the
    // owner may buy up to 1 grain (2 food) and 1 vegetable (4 food). Each
    // affordable purchase is its own optional offer, so the printed "may"
    // and the per-kind limit are both respected.
    if crate::model::HARVEST_ROUNDS.contains(&game.public.round) {
        for player in &game.public.players {
            let Some(played_order) = player.played_cards.iter().position(|id| id == "B070") else {
                continue;
            };
            let Some(def) = game.card_set.definition("B070") else {
                continue;
            };
            for effect in &def.effects {
                let crate::cards::CardEffect::StartRoundBuyCropsIfHarvestRound { offers } = effect
                else {
                    continue;
                };
                for purchase in offers {
                    if player.supply.get(Good::Food) < purchase.cost_food {
                        continue;
                    }
                    let mut receive = ResourceBundle::default();
                    match purchase.gain_good {
                        Good::Grain => receive.grain = purchase.gain_amount,
                        Good::Vegetable => receive.vegetable = purchase.gain_amount,
                        _ => continue,
                    }
                    queue.enqueue(RoundBoundaryOffer {
                        stage: RoundBoundaryStage::AfterRoundCardReveal,
                        player: player.id,
                        card_id: "B070".into(),
                        played_order,
                        kind: RoundBoundaryOfferKind::OptionalExchange {
                            give: ResourceBundle {
                                food: purchase.cost_food,
                                ..ResourceBundle::default()
                            },
                            receive,
                        },
                        optional: true,
                    });
                }
            }
        }
    }
    // B081 手引き車 (Handcart): before each work phase the owner may take 1
    // building resource from at most 1 accumulation space that meets the
    // printed threshold (6/5/4/4 wood/clay/reed/stone). The offer lists the
    // qualifying spaces; declining takes nothing.
    for player in &game.public.players {
        let Some(played_order) = player.played_cards.iter().position(|id| id == "B081") else {
            continue;
        };
        let Some(def) = game.card_set.definition("B081") else {
            continue;
        };
        for effect in &def.effects {
            let crate::cards::CardEffect::WorkPhaseStartTakeFromAccumulationThreshold {
                wood_min,
                clay_min,
                reed_min,
                stone_min,
                take_amount,
            } = effect
            else {
                continue;
            };
            let thresholds = [
                (Good::Wood, *wood_min),
                (Good::Clay, *clay_min),
                (Good::Reed, *reed_min),
                (Good::Stone, *stone_min),
            ];
            let candidates = crate::space_accum::threshold_building_resource_candidates(
                &game.public.accumulations,
                &game.public.space_extra_goods,
                game.config.players,
                &thresholds,
                *take_amount,
            );
            if candidates.is_empty() {
                continue;
            }
            let best = crate::space_accum::select_threshold_building_resource_space(
                &game.public.accumulations,
                &game.public.space_extra_goods,
                game.config.players,
                &thresholds,
                *take_amount,
            );
            let mut options: Vec<_> = candidates
                .into_iter()
                .map(|(space, good, amount)| AccumulationTakeOption {
                    space,
                    good,
                    amount,
                })
                .collect();
            if let Some((space, _, _)) = best {
                if let Some(index) = options.iter().position(|option| option.space == space) {
                    options.rotate_left(index);
                }
            }
            queue.enqueue(RoundBoundaryOffer {
                stage: RoundBoundaryStage::WorkPhaseStart,
                player: player.id,
                card_id: "B081".into(),
                played_order,
                kind: RoundBoundaryOfferKind::AccumulationTake { options },
                optional: true,
            });
        }
    }
    // B089 馬手 (Groom): once the owner lives in a stone house, at the start
    // of each round they may build exactly 1 stable for the printed wood
    // cost at a legal site. Only affordable builds with a free site are
    // offered.
    for player in &game.public.players {
        let Some(played_order) = player.played_cards.iter().position(|id| id == "B089") else {
            continue;
        };
        let Some(def) = game.card_set.definition("B089") else {
            continue;
        };
        for effect in &def.effects {
            let crate::cards::CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } = effect
            else {
                continue;
            };
            if player.house != crate::model::House::Stone
                || player.supply.get(Good::Wood) < *wood_cost
            {
                continue;
            }
            let cells = crate::engine::free_stable_site_candidates(
                player,
                crate::cards::StablePlacementScope::AnySite,
            );
            if cells.is_empty() {
                continue;
            }
            queue.enqueue(RoundBoundaryOffer {
                stage: RoundBoundaryStage::WorkPhaseStart,
                player: player.id,
                card_id: "B089".into(),
                played_order,
                kind: RoundBoundaryOfferKind::StoneHouseStable {
                    cells,
                    wood_cost: *wood_cost,
                },
                optional: true,
            });
        }
    }
    if !game.card_set.definition("E102").is_some_and(|card| {
        card.effects.iter().any(|effect| {
            matches!(
                effect,
                crate::cards::CardEffect::StartRoundBuyGoodForFamilyFood { .. }
            )
        })
    }) {
        return start_round_boundary_channel(game, queue);
    }
    for player in &game.public.players {
        let Some(played_order) = player.played_cards.iter().position(|id| id == "E102") else {
            continue;
        };
        let options = acquirer::choices(player, &game.card_set.definitions);
        if !options.is_empty() {
            queue.enqueue(RoundBoundaryOffer {
                stage: RoundBoundaryStage::BeforeRoundStart,
                player: player.id,
                card_id: "E102".into(),
                played_order,
                kind: RoundBoundaryOfferKind::AcquirerPurchase {
                    cost: u32::from(player.family),
                    options,
                },
                optional: true,
            });
        }
    }
    start_round_boundary_channel(game, queue)
}

pub(crate) fn opening_offer(pending: &PendingDecision) -> Option<RoundBoundaryOffer> {
    if !matches!(
        &pending.kind, PendingKind::Custom { source_card, .. } if matches!(source_card.as_str(), "E102" | "E088" | "C143" | "B070" | "B081" | "B089" | "B114" | "E162" | "E126" | "B135")
    ) || pending.context.get("type")?.as_str()? != ROUND_BOUNDARY_OFFER_CONTEXT_TYPE
    {
        return None;
    }
    let offer: RoundBoundaryOffer =
        serde_json::from_value(pending.context.get("offer")?.clone()).ok()?;
    let valid = matches!(
        (&*offer.card_id, &offer.kind),
        ("E102", RoundBoundaryOfferKind::AcquirerPurchase { .. })
            | ("E088", RoundBoundaryOfferKind::FenceMaster { .. })
            | ("C143", RoundBoundaryOfferKind::OptionalExchange { .. })
            | ("B070", RoundBoundaryOfferKind::OptionalExchange { .. })
            | ("B081", RoundBoundaryOfferKind::AccumulationTake { .. })
            | ("B089", RoundBoundaryOfferKind::StoneHouseStable { .. })
            | (
                "B114" | "E126",
                RoundBoundaryOfferKind::ResourceChoice { .. }
            )
            | ("E162", RoundBoundaryOfferKind::Entrepreneur)
            | ("B135", RoundBoundaryOfferKind::NutritionExpert { .. })
    );
    (valid && offer.player == pending.player
        && matches!(&pending.kind, PendingKind::Custom { source_card, .. } if source_card == &offer.card_id))
        .then_some(offer)
}

pub(crate) fn entrepreneur_food(game: &Game, seat: usize) -> u32 {
    game.public
        .card_accumulations
        .get(&seat)
        .and_then(|cards| cards.get("E162"))
        .and_then(|goods| goods.get(&Good::Food))
        .copied()
        .unwrap_or(0)
}

pub(crate) fn entrepreneur_missing_goods(player: &Player) -> Vec<Good> {
    [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
        .into_iter()
        .filter(|good| player.supply.get(*good) == 0)
        .collect()
}

fn resolve_entrepreneur(
    game: &mut Game,
    offer: &RoundBoundaryOffer,
    resolution: RoundBoundaryResolution,
) -> Result<(), String> {
    if !matches!(&offer.kind, RoundBoundaryOfferKind::Entrepreneur)
        || !game
            .public
            .players
            .get(offer.player)
            .is_some_and(|p| p.played_cards.iter().any(|id| id == "E162"))
    {
        return Err("stale E162 round-start choice".into());
    }
    let (deposit, good) = match resolution {
        RoundBoundaryResolution::Decline => return Ok(()),
        RoundBoundaryResolution::AcceptEntrepreneur { deposit, good } => (deposit, good),
        _ => return Err("invalid E162 choice".into()),
    };
    let player = &game.public.players[offer.player];
    let missing = entrepreneur_missing_goods(player);
    if !match good {
        Some(good) => missing.contains(&good),
        None => missing.is_empty(),
    } {
        return Err("E162 requires a missing building resource".into());
    }
    let reserve = entrepreneur_food(game, offer.player);
    let next = if deposit {
        if player.supply.food == 0 {
            return Err("E162 needs one food in supply".into());
        }
        reserve.checked_add(1).ok_or("E162 reserve overflow")?
    } else {
        reserve
            .checked_sub(1)
            .ok_or("E162 needs one food on the card")?
    };
    let player = &mut game.public.players[offer.player];
    if deposit {
        player.supply.food -= 1;
    }
    if let Some(good) = good {
        player.supply.set(good, 1);
    }
    // Empty reserves must not leave zero counters or empty ledger maps:
    // canonical save validation rejects them.
    if next == 0 {
        if let Some(cards) = game.public.card_accumulations.get_mut(&offer.player) {
            if let Some(goods) = cards.get_mut("E162") {
                goods.remove(&Good::Food);
                if goods.is_empty() {
                    cards.remove("E162");
                }
            }
            if cards.is_empty() {
                game.public.card_accumulations.remove(&offer.player);
            }
        }
    } else {
        game.public
            .card_accumulations
            .entry(offer.player)
            .or_default()
            .entry("E162".into())
            .or_default()
            .insert(Good::Food, next);
    }
    Ok(())
}

fn b135_available_animals(player: &Player) -> Vec<Animal> {
    if player.supply.grain == 0 || player.supply.vegetable == 0 {
        return vec![];
    }
    [Animal::Sheep, Animal::Boar, Animal::Cattle]
        .into_iter()
        .filter(|&animal| player.animal_count(animal) > 0)
        .collect()
}

// Refresh only B135 at its existing queue turn. No other card's timing,
// options, or continuation is changed.
fn prepare_b135_offer(game: &Game, offer: &mut RoundBoundaryOffer) -> bool {
    let RoundBoundaryOfferKind::NutritionExpert { animals } = &mut offer.kind else {
        return true;
    };
    let player = &game.public.players[offer.player];
    if !player.played_cards.iter().any(|id| id == "B135") {
        return false;
    }
    *animals = b135_available_animals(player);
    !animals.is_empty()
}

fn resolve_b135(
    game: &mut Game,
    offer: &RoundBoundaryOffer,
    resolution: RoundBoundaryResolution,
) -> Result<(), String> {
    let RoundBoundaryOfferKind::NutritionExpert { animals } = &offer.kind else {
        return Err("invalid B135 offer".into());
    };
    let index = match resolution {
        RoundBoundaryResolution::Decline => return Ok(()),
        RoundBoundaryResolution::AcceptAnimalChoice { option_index } => option_index,
        _ => return Err("invalid B135 choice".into()),
    };
    let animal = *animals.get(index).ok_or("B135 animal not offered")?;
    let player = &game.public.players[offer.player];
    if !player.played_cards.iter().any(|id| id == "B135")
        || !b135_available_animals(player).contains(&animal)
    {
        return Err("stale B135 exchange".into());
    }
    let mut next = player.clone();
    next.supply.pay(Good::Grain, 1)?;
    next.supply.pay(Good::Vegetable, 1)?;
    crate::field_sow_occ_ops::remove_animals_from_any_location(&mut next, animal, 1)?;
    // Spending grain also shrinks C086. Return surplus immediately, after
    // the selected animal is paid and before the next opening offer.
    crate::card_animal_hold::enforce_capacity(&mut next, &game.card_set.definitions);
    next.supply.food = next
        .supply
        .food
        .checked_add(5)
        .ok_or("B135 food overflow")?;
    next.bonus_points = next
        .bonus_points
        .checked_add(2)
        .ok_or("B135 points overflow")?;
    game.public.players[offer.player] = next;
    Ok(())
}

pub(crate) fn resolve_opening_offer(
    game: &mut Game,
    offer: &RoundBoundaryOffer,
    resolution: RoundBoundaryResolution,
) -> Result<(), String> {
    if let RoundBoundaryOfferKind::FenceMaster { options } = &offer.kind {
        let round = game.public.round;
        return fence_master::resolve(
            &mut game.public.players[offer.player],
            round,
            options,
            resolution,
        );
    }
    if offer.card_id == "E162" {
        return resolve_entrepreneur(game, offer, resolution);
    }
    if offer.card_id == "B135" {
        return resolve_b135(game, offer, resolution);
    }
    if offer.card_id == "C143" {
        if matches!(&resolution, RoundBoundaryResolution::AcceptExchange)
            && game.public.card_uses.get("C143").copied().unwrap_or(0) > 0
        {
            return Err("C143 purchase already used this round".into());
        }
        let player = &mut game.public.players[offer.player];
        if !player.played_cards.iter().any(|id| id == "C143") {
            return Err("stale C143 purchase".into());
        }
        let record = apply_offer_resolution(player, offer, &resolution)?;
        // A declined opening offer does not consume the recurring purchase.
        // A paid opening offer and the owner's later anytime action share
        // the existing round-use ledger (cleared in Game::start_round).
        if record.accepted {
            game.public.card_uses.insert("C143".into(), 1);
        }
        return Ok(());
    }
    if offer.card_id == "E126" {
        let player = &mut game.public.players[offer.player];
        if player.house != crate::model::House::Stone
            || !player.played_cards.iter().any(|id| id == "E126")
        {
            return Err("stale E126 round-start choice".into());
        }
        apply_offer_resolution(player, offer, &resolution)?;
        return Ok(());
    }
    if offer.card_id == "B114" {
        let player = &mut game.public.players[offer.player];
        if !player.played_cards.iter().any(|id| id == "B114")
            || player.family != 2
            || player.rooms() < 3
        {
            return Err("stale B114 round-start choice".into());
        }
        apply_offer_resolution(player, offer, &resolution)?;
        return Ok(());
    }
    if offer.card_id == "B070" {
        let RoundBoundaryOfferKind::OptionalExchange { give, receive } = &offer.kind else {
            return Err("invalid B070 offer".into());
        };
        let grain = receive.grain;
        let food_cost = give.food;
        let accepted = {
            let player = &mut game.public.players[offer.player];
            // An earlier accepted purchase of the same round can leave the
            // later printed offer unaffordable; treat it as declined.
            if matches!(&resolution, RoundBoundaryResolution::AcceptExchange)
                && player.supply.get(Good::Food) < food_cost
            {
                return Ok(());
            }
            apply_offer_resolution(player, offer, &resolution)?.accepted
        };
        if accepted && grain > 0 {
            crate::card_events::settle_game_grain_receipt(
                game,
                offer.player,
                grain,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
        return Ok(());
    }
    if offer.card_id == "B089" {
        if !game.public.players[offer.player]
            .played_cards
            .iter()
            .any(|id| id == "B089")
        {
            return Err("stale B089 build".into());
        }
        let player = &mut game.public.players[offer.player];
        apply_offer_resolution(player, offer, &resolution)?;
        return Ok(());
    }
    if offer.card_id == "B081" {
        if !game.public.players[offer.player]
            .played_cards
            .iter()
            .any(|id| id == "B081")
        {
            return Err("stale B081 take".into());
        }
        let RoundBoundaryOfferKind::AccumulationTake { options } = &offer.kind else {
            return Err("invalid B081 offer".into());
        };
        match resolution {
            RoundBoundaryResolution::Decline => return Ok(()),
            RoundBoundaryResolution::AcceptAccumulationTake { space } => {
                let Some(choice) = options.iter().find(|option| option.space == space) else {
                    return Err("B081 take is not one of the offered spaces".into());
                };
                let players = game.config.players;
                let mut supply = game.public.players[offer.player].supply.clone();
                crate::space_accum::take_building_resource_from_accumulation_maps(
                    &mut game.public.accumulations,
                    &mut game.public.space_extra_goods,
                    players,
                    &mut supply,
                    choice.space,
                    choice.good,
                    choice.amount,
                )?;
                game.public.players[offer.player].supply = supply;
                return Ok(());
            }
            _ => return Err("invalid B081 take choice".into()),
        }
    }
    let RoundBoundaryOfferKind::AcquirerPurchase { cost, options } = &offer.kind else {
        return Err("invalid E102 offer".into());
    };
    let player = &mut game.public.players[offer.player];
    if !player.played_cards.iter().any(|id| id == "E102") || *cost != u32::from(player.family) {
        return Err("stale E102 purchase".into());
    }
    match resolution {
        RoundBoundaryResolution::Decline => Ok(()),
        RoundBoundaryResolution::AcceptAcquirerPurchase { purchase }
            if options.contains(&purchase) =>
        {
            let grain = purchase == AcquirerPurchase::Grain;
            let before = player.family;
            acquirer::buy(player, purchase, &game.card_set)?;
            if grain {
                crate::card_events::settle_grain_receipt(
                    player,
                    &mut game.public.card_accumulations,
                    &mut game.public.card_uses_game,
                    game.public.round,
                    1,
                    crate::trigger_phase::GainSource::CardEffect,
                )?;
                crate::card_events::settle_family_growth(game, offer.player, before)?;
            }
            Ok(())
        }
        _ => Err("invalid E102 purchase choice".into()),
    }
}

/// Builds a `PendingDecision` for `offer` with `continuation` attached.
pub fn build_pending_decision(
    decision_id: u64,
    offer: &RoundBoundaryOffer,
    continuation: RoundBoundaryContinuation,
    state_hash_before: String,
) -> PendingDecision {
    let offer_value = serde_json::to_value(offer).unwrap_or(serde_json::Value::Null);
    PendingDecision {
        id: decision_id,
        player: offer.player,
        kind: PendingKind::Custom {
            source_card: offer.card_id.clone(),
            payload: serde_json::json!({
                "type": ROUND_BOUNDARY_OFFER_CONTEXT_TYPE,
                "stage": offer.stage,
                "optional": offer.optional,
            }),
        },
        state_hash_before,
        context: serde_json::json!({
            "type": ROUND_BOUNDARY_OFFER_CONTEXT_TYPE,
            "offer": offer_value,
        }),
        continuation: Continuation::RoundBoundary(Box::new(continuation)),
    }
}

/// Opens a round-boundary offer sequence on `game`.
///
/// Sorts `queue` in clockwise seat order starting from `game.public.start_player`
/// and by `played_order`, then pauses on the first offer (or returns
/// [`Transition::Completed`] if the queue is empty).
pub fn start_round_boundary_channel(
    game: &mut Game,
    mut queue: RoundBoundaryQueue,
) -> Result<Transition, String> {
    if game.pending.is_some() {
        return Err("cannot start round-boundary channel while a decision is pending".to_string());
    }
    let num_players = game.public.players.len();
    queue.sort_clockwise_and_card_order(game.public.start_player, num_players);
    let first = loop {
        let Some(mut offer) = queue.pop_next() else {
            return Ok(Transition::Completed);
        };
        if prepare_b135_offer(game, &mut offer) {
            break offer;
        }
    };
    let decision_id = game.next_decision_id.max(1);
    game.next_decision_id = decision_id.checked_add(1).ok_or("decision ID overflow")?;
    let cont = RoundBoundaryContinuation {
        round: game.public.round,
        current_stage: first.stage,
        remaining: queue.offers,
        next_decision_id: game.next_decision_id,
    };
    let hash_before = game.state_hash();
    let decision = build_pending_decision(decision_id, &first, cont, hash_before);
    game.pending = Some(decision.clone());
    Ok(Transition::Paused(Box::new(decision)))
}

/// Applies `resolution` to `player` for `offer`.
pub fn apply_offer_resolution(
    player: &mut Player,
    offer: &RoundBoundaryOffer,
    resolution: &RoundBoundaryResolution,
) -> Result<RoundBoundaryResolutionRecord, String> {
    match resolution {
        RoundBoundaryResolution::Decline => {
            if !offer.optional {
                return Err(format!(
                    "round-boundary offer from {} is mandatory and cannot be declined",
                    offer.card_id
                ));
            }
            Ok(RoundBoundaryResolutionRecord {
                stage: offer.stage,
                player: offer.player,
                card_id: offer.card_id.clone(),
                accepted: false,
                chosen_animal: None,
                granted_action_tag: None,
            })
        }
        RoundBoundaryResolution::AcceptPayForGain => match &offer.kind {
            RoundBoundaryOfferKind::OptionalPayForGain { cost, gain } => {
                cost.deduct_from(&mut player.supply)?;
                gain.grant_to(&mut player.supply)?;
                Ok(RoundBoundaryResolutionRecord {
                    stage: offer.stage,
                    player: offer.player,
                    card_id: offer.card_id.clone(),
                    accepted: true,
                    chosen_animal: None,
                    granted_action_tag: None,
                })
            }
            _ => Err("AcceptPayForGain does not match offer kind".to_string()),
        },
        RoundBoundaryResolution::AcceptAnimalChoice { option_index } => match &offer.kind {
            RoundBoundaryOfferKind::OptionalAnimalChoice { options } => {
                let chosen = options
                    .get(*option_index)
                    .ok_or_else(|| format!("animal choice index {option_index} out of range"))?;
                chosen.cost.deduct_from(&mut player.supply)?;
                Ok(RoundBoundaryResolutionRecord {
                    stage: offer.stage,
                    player: offer.player,
                    card_id: offer.card_id.clone(),
                    accepted: true,
                    chosen_animal: Some(chosen.animal),
                    granted_action_tag: None,
                })
            }
            _ => Err("AcceptAnimalChoice does not match offer kind".to_string()),
        },
        RoundBoundaryResolution::AcceptActionGrant => match &offer.kind {
            RoundBoundaryOfferKind::OptionalActionGrant {
                action_tag, cost, ..
            } => {
                cost.deduct_from(&mut player.supply)?;
                Ok(RoundBoundaryResolutionRecord {
                    stage: offer.stage,
                    player: offer.player,
                    card_id: offer.card_id.clone(),
                    accepted: true,
                    chosen_animal: None,
                    granted_action_tag: Some(action_tag.clone()),
                })
            }
            _ => Err("AcceptActionGrant does not match offer kind".to_string()),
        },
        RoundBoundaryResolution::BuildFences { .. } => {
            Err("E088 requires the opening resolver".into())
        }
        RoundBoundaryResolution::AcceptAcquirerPurchase { .. } => {
            Err("E102 requires the game purchase resolver".into())
        }
        RoundBoundaryResolution::AcceptExchange => match &offer.kind {
            RoundBoundaryOfferKind::OptionalExchange { give, receive } => {
                give.deduct_from(&mut player.supply)?;
                receive.grant_to(&mut player.supply)?;
                Ok(RoundBoundaryResolutionRecord {
                    stage: offer.stage,
                    player: offer.player,
                    card_id: offer.card_id.clone(),
                    accepted: true,
                    chosen_animal: None,
                    granted_action_tag: None,
                })
            }
            _ => Err("AcceptExchange does not match offer kind".to_string()),
        },
        RoundBoundaryResolution::BuildStoneHouseStable { cell } => match &offer.kind {
            RoundBoundaryOfferKind::StoneHouseStable { cells, wood_cost }
                if cells.contains(cell) =>
            {
                crate::engine::build_free_stable(player, *cell, *wood_cost)?;
                Ok(RoundBoundaryResolutionRecord {
                    stage: offer.stage,
                    player: offer.player,
                    card_id: offer.card_id.clone(),
                    accepted: true,
                    chosen_animal: None,
                    granted_action_tag: None,
                })
            }
            RoundBoundaryOfferKind::StoneHouseStable { .. } => {
                Err("BuildStoneHouseStable site is not offered".to_string())
            }
            _ => Err("BuildStoneHouseStable does not match offer kind".to_string()),
        },
        RoundBoundaryResolution::AcceptAccumulationTake { .. } => {
            Err("B081 requires the opening resolver".into())
        }
        RoundBoundaryResolution::AcceptEntrepreneur { .. } => {
            Err("E162 requires the opening resolver".into())
        }
        RoundBoundaryResolution::AcceptResourceChoice { option_index } => match &offer.kind {
            RoundBoundaryOfferKind::ResourceChoice { options } => {
                let chosen = options
                    .get(*option_index)
                    .ok_or_else(|| format!("resource choice index {option_index} out of range"))?;
                chosen.grant_to(&mut player.supply)?;
                Ok(RoundBoundaryResolutionRecord {
                    stage: offer.stage,
                    player: offer.player,
                    card_id: offer.card_id.clone(),
                    accepted: true,
                    chosen_animal: None,
                    granted_action_tag: None,
                })
            }
            _ => Err("AcceptResourceChoice does not match offer kind".to_string()),
        },
    }
}

/// Resumes a `Continuation::RoundBoundary` after the current offer resolves.
///
/// If more offers remain, installs the next `PendingDecision` and returns
/// [`Transition::Paused`]; otherwise returns [`Transition::Completed`].
pub fn resume_round_boundary(
    game: &mut Game,
    mut cont: RoundBoundaryContinuation,
) -> Result<Transition, String> {
    let next_offer = loop {
        if cont.remaining.is_empty() {
            return Ok(Transition::Completed);
        }
        let mut offer = cont.remaining.remove(0);
        if prepare_b135_offer(game, &mut offer) {
            break offer;
        }
    };
    let decision_id = game.next_decision_id.max(cont.next_decision_id).max(1);
    game.next_decision_id = decision_id.checked_add(1).ok_or("decision ID overflow")?;
    cont.current_stage = next_offer.stage;
    cont.next_decision_id = game.next_decision_id;
    let hash_before = game.state_hash();
    let decision = build_pending_decision(decision_id, &next_offer, cont, hash_before);
    game.pending = Some(decision.clone());
    Ok(Transition::Paused(Box::new(decision)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Config;
    use crate::pending::PendingResolution;

    #[test]
    fn stage_progression_is_strictly_ordered_and_distinct() {
        assert_eq!(
            RoundBoundaryStage::BeforeRoundStart.next(),
            Some(RoundBoundaryStage::PrepPhaseStart)
        );
        assert_eq!(
            RoundBoundaryStage::PrepPhaseStart.next(),
            Some(RoundBoundaryStage::AfterRoundCardReveal)
        );
        assert_eq!(
            RoundBoundaryStage::AfterRoundCardReveal.next(),
            Some(RoundBoundaryStage::WorkPhaseStart)
        );
        assert_eq!(RoundBoundaryStage::WorkPhaseStart.next(), None);
        for stage in RoundBoundaryStage::ALL {
            assert!(stage.is_round_start_boundary());
        }
    }

    #[test]
    fn target_card_timings_pin_b070_and_peers() {
        let b070 = round_boundary_timing_for("B070").expect("B070 timing registered");
        assert_eq!(b070.stage, RoundBoundaryStage::AfterRoundCardReveal);
        assert_eq!(b070.channel, "optional_exchange");

        assert_eq!(
            round_boundary_timing_for("E102").map(|t| t.stage),
            Some(RoundBoundaryStage::BeforeRoundStart)
        );
        for id in ["C103", "B089", "A096", "B110"] {
            assert_eq!(
                round_boundary_timing_for(id).map(|t| t.stage),
                Some(RoundBoundaryStage::WorkPhaseStart),
                "unexpected stage for {id}"
            );
        }
    }

    #[test]
    fn queue_orders_by_stage_clockwise_seat_and_played_order() {
        let mut q = RoundBoundaryQueue::new();
        q.enqueue(RoundBoundaryOffer {
            stage: RoundBoundaryStage::WorkPhaseStart,
            player: 0,
            card_id: "B089".to_string(),
            played_order: 1,
            kind: RoundBoundaryOfferKind::OptionalPayForGain {
                cost: ResourceBundle {
                    food: 1,
                    ..ResourceBundle::default()
                },
                gain: ResourceBundle {
                    wood: 1,
                    ..ResourceBundle::default()
                },
            },
            optional: true,
        });
        q.enqueue(RoundBoundaryOffer {
            stage: RoundBoundaryStage::WorkPhaseStart,
            player: 2,
            card_id: "A096".to_string(),
            played_order: 2,
            kind: RoundBoundaryOfferKind::OptionalActionGrant {
                action_tag: "minor_improvement".to_string(),
                cost: ResourceBundle::default(),
                free_action: true,
            },
            optional: true,
        });
        q.enqueue(RoundBoundaryOffer {
            stage: RoundBoundaryStage::WorkPhaseStart,
            player: 2,
            card_id: "C103".to_string(),
            played_order: 0,
            kind: RoundBoundaryOfferKind::OptionalAnimalChoice {
                options: vec![AnimalChoiceOption {
                    animal: RoundBoundaryAnimal::Sheep,
                    count: 1,
                    cost: ResourceBundle::default(),
                }],
            },
            optional: true,
        });
        q.enqueue(RoundBoundaryOffer {
            stage: RoundBoundaryStage::AfterRoundCardReveal,
            player: 1,
            card_id: "B070".to_string(),
            played_order: 0,
            kind: RoundBoundaryOfferKind::OptionalExchange {
                give: ResourceBundle {
                    grain: 1,
                    ..ResourceBundle::default()
                },
                receive: ResourceBundle {
                    food: 2,
                    ..ResourceBundle::default()
                },
            },
            optional: true,
        });

        // Start player is seat 2 in a 4-player game -> clockwise order is 2, 3, 0, 1.
        // Stage ordering comes first: AfterRoundCardReveal (B070) precedes WorkPhaseStart.
        q.sort_clockwise_and_card_order(2, 4);
        let ids: Vec<String> = q.offers.iter().map(|o| o.card_id.clone()).collect();
        assert_eq!(ids, vec!["B070", "C103", "A096", "B089"]);
    }

    #[test]
    fn suspend_resume_chain_handles_accept_decline_and_serde_roundtrip() {
        let mut game = Game::new(Config {
            players: 3,
            ..Config::default()
        });
        game.public.start_player = 1;
        game.public.players[1].supply.food = 2;
        game.public.players[2].supply.food = 0;
        game.public.players[2].supply.grain = 1;

        let mut q = RoundBoundaryQueue::new();
        q.enqueue(RoundBoundaryOffer {
            stage: RoundBoundaryStage::AfterRoundCardReveal,
            player: 2,
            card_id: "B070".to_string(),
            played_order: 0,
            kind: RoundBoundaryOfferKind::OptionalExchange {
                give: ResourceBundle {
                    grain: 1,
                    ..ResourceBundle::default()
                },
                receive: ResourceBundle {
                    food: 3,
                    ..ResourceBundle::default()
                },
            },
            optional: true,
        });
        q.enqueue(RoundBoundaryOffer {
            stage: RoundBoundaryStage::WorkPhaseStart,
            player: 1,
            card_id: "B089".to_string(),
            played_order: 0,
            kind: RoundBoundaryOfferKind::OptionalPayForGain {
                cost: ResourceBundle {
                    food: 2,
                    ..ResourceBundle::default()
                },
                gain: ResourceBundle {
                    stone: 1,
                    ..ResourceBundle::default()
                },
            },
            optional: true,
        });

        let t1 = start_round_boundary_channel(&mut game, q).expect("channel starts");
        assert!(matches!(t1, Transition::Paused(_)));
        let pending_1 = game.pending().expect("first offer pending");
        assert_eq!(pending_1.player, 2);

        // Save/restore round-trip while paused preserves pending decision & state_hash.
        let hash_while_paused = game.state_hash();
        let saved = serde_json::to_string(&game).expect("serialize paused game");
        let mut restored: Game = serde_json::from_str(&saved).expect("deserialize paused game");
        assert_eq!(restored.state_hash(), hash_while_paused);

        // Player 2 accepts B070 exchange (1 grain -> 3 food).
        let res_accept = PendingResolution::Custom {
            payload: serde_json::to_value(RoundBoundaryResolution::AcceptExchange).unwrap(),
        };
        let t2 = restored
            .resolve_pending_and_resume(res_accept)
            .expect("first offer resolves");
        assert!(matches!(t2, Transition::Paused(_)));
        assert_eq!(restored.public.players[2].supply.grain, 0);
        assert_eq!(restored.public.players[2].supply.food, 3);

        // Next pending is player 1's B089; player 1 declines.
        let pending_2 = restored.pending().expect("second offer pending");
        assert_eq!(pending_2.player, 1);
        let res_decline = PendingResolution::Custom {
            payload: serde_json::to_value(RoundBoundaryResolution::Decline).unwrap(),
        };
        let t3 = restored
            .resolve_pending_and_resume(res_decline)
            .expect("second offer resolves");
        assert_eq!(t3, Transition::Completed);
        assert!(restored.pending().is_none());
        assert_eq!(restored.public.players[1].supply.food, 2);
        assert_eq!(restored.public.players[1].supply.stone, 0);
    }

    #[test]
    fn empty_channel_completes_without_mutating_v5_state_hash() {
        let mut game = Game::new(Config::default());
        let before_hash = game.state_hash();
        let outcome =
            start_round_boundary_channel(&mut game, RoundBoundaryQueue::new()).expect("empty ok");
        assert_eq!(outcome, Transition::Completed);
        assert_eq!(game.state_hash(), before_hash);
    }

    #[test]
    fn b135_refreshes_species_and_exchanges_atomically() {
        let mut game = Game::new(Config {
            players: 3,
            seed: 135,
            additional_action_space_enabled: false,
        });
        let owner = &mut game.public.players[0];
        owner.played_cards.push("B135".into());
        owner.supply.grain = 1;
        owner.supply.vegetable = 1;
        owner.pet = Some(Animal::Sheep);
        owner.farm[14].stable = true;
        owner.farm[14].stable_animal = Some(Animal::Boar);
        let mut offer = RoundBoundaryOffer {
            stage: RoundBoundaryStage::BeforeRoundStart,
            player: 0,
            card_id: "B135".into(),
            played_order: 0,
            kind: RoundBoundaryOfferKind::NutritionExpert { animals: vec![] },
            optional: true,
        };
        assert!(prepare_b135_offer(&game, &mut offer));
        assert_eq!(
            offer.kind,
            RoundBoundaryOfferKind::NutritionExpert {
                animals: vec![Animal::Sheep, Animal::Boar],
            }
        );
        let before = game.public.clone();
        assert!(resolve_b135(
            &mut game,
            &offer,
            RoundBoundaryResolution::AcceptAnimalChoice { option_index: 2 }
        )
        .is_err());
        assert_eq!(game.public, before);
        resolve_b135(&mut game, &offer, RoundBoundaryResolution::Decline).unwrap();
        assert_eq!(game.public, before);
        for (index, species) in [(0, Animal::Sheep), (1, Animal::Boar)] {
            let mut branch = game.clone();
            resolve_b135(
                &mut branch,
                &offer,
                RoundBoundaryResolution::AcceptAnimalChoice {
                    option_index: index,
                },
            )
            .unwrap();
            let owner = &branch.public.players[0];
            assert_eq!(owner.animal_count(species), 0);
            assert_eq!(owner.supply.grain, 0);
            assert_eq!(owner.supply.vegetable, 0);
            assert_eq!(owner.supply.food, before.players[0].supply.food + 5);
            assert_eq!(owner.bonus_points, before.players[0].bonus_points + 2);
            assert_eq!(branch.public.players[1..], before.players[1..]);
            assert!(!prepare_b135_offer(&branch, &mut offer.clone()));
        }
        game.public.players[0].pet = None;
        game.public.players[0].farm[14].stable_animal = None;
        assert!(!prepare_b135_offer(&game, &mut offer));
        assert!(resolve_b135(
            &mut game,
            &offer,
            RoundBoundaryResolution::AcceptAnimalChoice { option_index: 0 }
        )
        .is_err());
    }

    #[test]
    fn b135_payment_enforces_c086_capacity_after_selected_animal() {
        use crate::card_animal_hold::{CardAnimalHolding, SlotCapacity, SlotKind};
        let mut game = Game::new(Config {
            players: 3,
            seed: 135,
            additional_action_space_enabled: false,
        });
        let owner = &mut game.public.players[0];
        owner.played_cards.extend(["B135".into(), "C086".into()]);
        owner.supply.grain = 1;
        owner.supply.vegetable = 1;
        owner.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![6],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        let mut holding =
            CardAnimalHolding::new("C086", SlotKind::Mixed, SlotCapacity::PerGrainInSupply);
        holding.animals.push(Animal::Boar);
        owner.card_animal_holdings.push(holding);
        let mut offer = RoundBoundaryOffer {
            stage: RoundBoundaryStage::BeforeRoundStart,
            player: 0,
            card_id: "B135".into(),
            played_order: 0,
            kind: RoundBoundaryOfferKind::NutritionExpert { animals: vec![] },
            optional: true,
        };
        assert!(prepare_b135_offer(&game, &mut offer));
        let before = game.public.players[0].clone();
        for index in [0, 1] {
            let mut branch = game.clone();
            resolve_b135(
                &mut branch,
                &offer,
                RoundBoundaryResolution::AcceptAnimalChoice {
                    option_index: index,
                },
            )
            .unwrap();
            let owner = &mut branch.public.players[0];
            assert_eq!(owner.supply.grain, 0);
            assert_eq!(owner.supply.vegetable, 0);
            assert_eq!(owner.supply.food, before.supply.food + 5);
            assert_eq!(owner.bonus_points, before.bonus_points + 2);
            assert_eq!(owner.animal_count(Animal::Sheep), u32::from(index == 1));
            assert_eq!(owner.animal_count(Animal::Boar), 0);
            assert!(owner.card_animal_holdings[0].animals.is_empty());
            // A following B114 grain receipt cannot resurrect a returned animal.
            owner.supply.gain(Good::Grain, 1);
            assert_eq!(owner.animal_count(Animal::Boar), 0);
        }
    }

    #[test]
    fn e162_all_goods_still_allows_food_movement_without_gain() {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 162,
                additional_action_space_enabled: false,
            },
            crate::cards::card_set_for_game(2, true),
        )
        .unwrap();
        game.public.players[0].played_cards.push("E162".into());
        for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            game.public.players[0].supply.set(good, 1);
        }
        game.public.players[0].supply.food = 1;
        let offer = RoundBoundaryOffer {
            stage: RoundBoundaryStage::BeforeRoundStart,
            player: 0,
            card_id: "E162".into(),
            played_order: 0,
            kind: RoundBoundaryOfferKind::Entrepreneur,
            optional: true,
        };
        let before = game.public.clone();
        assert!(resolve_entrepreneur(
            &mut game,
            &offer,
            RoundBoundaryResolution::AcceptEntrepreneur {
                deposit: true,
                good: Some(Good::Wood)
            }
        )
        .is_err());
        assert_eq!(game.public, before);
        assert!(resolve_entrepreneur(
            &mut game,
            &offer,
            RoundBoundaryResolution::AcceptEntrepreneur {
                deposit: false,
                good: None
            }
        )
        .is_err());
        assert_eq!(game.public, before);
        resolve_entrepreneur(
            &mut game,
            &offer,
            RoundBoundaryResolution::AcceptEntrepreneur {
                deposit: true,
                good: None,
            },
        )
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(entrepreneur_food(&game, 0), 1);
        resolve_entrepreneur(
            &mut game,
            &offer,
            RoundBoundaryResolution::AcceptEntrepreneur {
                deposit: false,
                good: None,
            },
        )
        .unwrap();
        assert_eq!(entrepreneur_food(&game, 0), 0);
        for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            assert_eq!(game.public.players[0].supply.get(good), 1);
        }
    }

    #[test]
    fn c143_round_opening_offers_optional_stone_purchase() {
        use crate::cards::card_set_for_game;
        let set = card_set_for_game(3, true);
        assert!(set.definition("C143").is_some());
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed: 143,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        game.public.players[0].played_cards.push("C143".into());
        game.public.players[0].supply.food = 2;
        game.public.players[0].supply.stone = 0;
        let transition = start_opening_offers(&mut game, &[]).expect("opening offers start");
        let Transition::Paused(pending) = transition else {
            panic!("C143 must open its optional round purchase, got {transition:?}");
        };
        assert_eq!(pending.player, 0);
        assert!(opening_offer(&pending).is_some());
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::to_value(RoundBoundaryResolution::AcceptExchange).unwrap(),
        })
        .expect("accepting the C143 purchase resolves");
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].supply.stone, 1);
    }

    #[test]
    fn c143_actual_deal_later_purchase_and_opening_share_round_quota() {
        use crate::engine::action_grant_tests::{draft, roundtrip, take};
        use crate::engine::{Action, AnytimePayload, Detail, FreeAction};

        let buy = FreeAction::CardAnytime {
            card_id: "C143".into(),
            effect_index: 2,
            payload: AnytimePayload::Quantity(1),
        };
        // Three independent ordinary deals: no food at opening, declined
        // opening, and accepted opening. All later food is taken on the board.
        for (on_play_accept, opening_accept) in
            [(true, None), (false, Some(false)), (false, Some(true))]
        {
            let mut game = draft("C143", 3);
            let initial = game.clone();
            let Transition::Paused(on_play) = game
                .apply_with_decisions(Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "C143".into(),
                    },
                })
                .unwrap()
            else {
                panic!("the printed on-play purchase must be optional");
            };
            assert!(matches!(
                on_play.kind,
                PendingKind::SpendResource { ref source_card, .. } if source_card == "C143"
            ));
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: on_play_accept.then_some(0),
            })
            .unwrap();
            assert_eq!(
                game.public.players[0].played_card_rounds.get("C143"),
                Some(&1)
            );
            for space in [Space::Fishing, Space::Forest] {
                take(&mut game, space);
            }
            assert_eq!(game.public.active_player, 0);
            assert!(!game.legal_anytime_actions(0).contains(&buy));
            assert!(game.apply_free(0, buy.clone()).is_err());
            for space in [Space::ClayPit, Space::ReedBank] {
                take(&mut game, space);
            }
            let transition = game
                .apply_with_decisions(Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                })
                .unwrap();
            if let Some(accept) = opening_accept {
                let Transition::Paused(pending) = transition else {
                    panic!("affordable opening should offer C143");
                };
                assert_eq!(opening_offer(&pending).unwrap().card_id, "C143");
                game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::to_value(if accept {
                        RoundBoundaryResolution::AcceptExchange
                    } else {
                        RoundBoundaryResolution::Decline
                    })
                    .unwrap(),
                })
                .unwrap();
            } else {
                assert!(matches!(transition, Transition::Completed));
            }
            assert_eq!(game.public.round, 2);
            assert!(game.pending.is_none());
            for space in [Space::DayLaborer, Space::Fishing, Space::Forest] {
                take(&mut game, space);
            }
            assert_eq!(game.public.active_player, 0);
            assert!(game.public.players[0].supply.food >= 2);
            if opening_accept == Some(true) {
                assert_eq!(game.public.card_uses.get("C143"), Some(&1));
                assert!(!game.legal_anytime_actions(0).contains(&buy));
            } else {
                assert!(game.legal_anytime_actions(0).contains(&buy));
                let before = game.public.clone();
                game.apply_free(0, buy.clone()).unwrap();
                assert_eq!(
                    game.public.players[0].supply.food,
                    before.players[0].supply.food - 2
                );
                assert_eq!(
                    game.public.players[0].supply.stone,
                    before.players[0].supply.stone + 1
                );
                assert_eq!(game.public.workers_placed, before.workers_placed);
                assert_eq!(game.public.work_quota, before.work_quota);
                assert_eq!(game.public.active_player, 0);
                assert_eq!(game.public.card_uses.get("C143"), Some(&1));
                assert!(!game.legal_anytime_actions(0).contains(&buy));
            }
            let hash = game.integrity_hash();
            assert!(game.apply_free(0, buy.clone()).is_err());
            assert_eq!(game.integrity_hash(), hash);
            roundtrip(initial.clone(), &game);

            // Open the next round using actual worker placements. A declined
            // optional opening does not use the new round's quota.
            for space in [Space::ClayPit, Space::ReedBank] {
                take(&mut game, space);
            }
            let transition = game
                .apply_with_decisions(Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                })
                .unwrap();
            if let Transition::Paused(pending) = transition {
                assert_eq!(opening_offer(&pending).unwrap().card_id, "C143");
                game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::to_value(RoundBoundaryResolution::Decline).unwrap(),
                })
                .unwrap();
            }
            assert_eq!(game.public.round, 3);
            assert_eq!(game.public.card_uses.get("C143"), None);
            for space in [Space::DayLaborer, Space::Fishing, Space::Forest] {
                take(&mut game, space);
            }
            assert!(game.legal_anytime_actions(0).contains(&buy));
            game.apply_free(0, buy.clone()).unwrap();
            roundtrip(initial, &game);
        }
    }
}
