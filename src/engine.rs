//! Transactional rule application. Detail policies live outside this module.
mod construction;
use construction::*;
pub(crate) use construction::{
    build_free_stable, build_room_with_reed_discount, build_stable_with_wood,
    can_build_room_with_reed_discount, can_renovate_with_card_discount, can_renovate_with_cost,
    default_room_build_sites, free_stable_site_candidates, renovate_with_cost, renovation_target,
    room_build_candidates, stable_site_available, take_clay_from_cells,
};
mod fencing;
use fencing::*;
pub(crate) use fencing::{
    build_free_single_cell_pasture, build_specified_pasture, fence_edges,
    free_single_cell_pasture_candidates,
};
pub use fencing::{
    general_split_candidate, single_cell_pasture, split_candidate, split_occupied_candidate,
};
mod baking;
pub(crate) use baking::bake_bread_max;
use baking::*;
mod animals;
pub use animals::place_animals;
pub(crate) use animals::rearrange_animals;
use animals::*;

use crate::breeding::BreedingPlan;
use crate::card_events::{
    dispatch_field_gained, dispatch_play_with_accumulations, DispatchContext,
};
use crate::card_zones::{play_from_hand, CardMoveCtx};
use crate::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use crate::model::*;
use crate::pending::Transition;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plant {
    pub cell: usize,
    pub crop: Crop,
    /// Whether to place the extra crop from B115 板金工の親方 on this field.
    /// Defaults to false for backward compatibility with older saves/replays.
    #[serde(default)]
    pub extra: bool,
}

#[cfg(test)]
mod future_round_reservation_tests;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalPlan {
    pub animal: Animal,
    pub to_pastures: Vec<(u8, u32)>,
    pub to_stables: Vec<usize>,
    pub pet: bool,
    pub cook: u32,
    pub discard: u32,
    /// Animals kept on card holding spaces (the common card-holding
    /// infrastructure, see `crate::card_animal_hold`): one entry per target
    /// card. Empty for saves and replays written before the feature existed.
    #[serde(default)]
    pub to_cards: Vec<CardAnimalMove>,
}
impl AnimalPlan {
    pub fn discard_all(animal: Animal, n: u32) -> Self {
        Self {
            animal,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: n,
            to_cards: vec![],
        }
    }
}
/// One placement onto a played card's animal-holding space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardAnimalMove {
    pub card_id: String,
    pub quantity: u32,
}
/// The complete final animal list of one card holding space, submitted by a
/// rearrangement free action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardAnimalState {
    pub card_id: String,
    pub animals: Vec<Animal>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastureOccupancy {
    pub animal: Option<Animal>,
    pub quantity: u32,
}
/// How a player acquires a major improvement. Paying its printed cost is
/// legal even if an exchangeable Fireplace is already owned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PurchaseMode {
    /// Compatibility behavior for older M1 actions: exchange the first
    /// owned Fireplace for a Cooking Hearth, otherwise pay the cost.
    Auto,
    Pay,
    Exchange(Improvement),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BakeAllocation {
    pub improvement: Improvement,
    pub grain: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Detail {
    None,
    MarketChoice(Good),
    PlayOccupation {
        card_id: String,
    },
    /// Play an occupation and choose its future round spaces at play time.
    PlayOccupationWithRoundSpaces {
        card_id: String,
        rounds: Vec<u8>,
    },
    PlayMinor {
        card_id: String,
    },
    /// Play a minor improvement and choose its future round spaces.
    PlayMinorWithRoundSpaces {
        card_id: String,
        rounds: Vec<u8>,
    },
    /// Play a minor improvement that chooses the first good in an alternating
    /// future-round sequence (B041 Hauberg).
    PlayMinorRoundSpaceOrder {
        card_id: String,
        first_payload: crate::model::RoundSpacePayload,
    },
    /// Play a minor improvement whose on-play effect offers a choice
    /// (`OnPlayChoiceGain`, e.g. C007 刈り鋏): `option` is the index into the
    /// card's option list. Kept as a separate detail so plain `PlayMinor`
    /// keeps applying the first option for legacy callers and validation can
    // fail closed on out-of-range choices.
    PlayMinorChoice {
        card_id: String,
        option: usize,
    },
    GrowWithMinor {
        card_id: String,
    },
    Plow {
        cell: usize,
    },
    Build {
        rooms: Vec<usize>,
        stables: Vec<usize>,
    },
    Fence {
        pastures: Vec<Vec<usize>>,
        /// How many of the new segments (after free fence wood) the owner pays
        /// in clay instead of wood while A016 踏み粘土 is played. `0` means
        /// the default split: wood first, clay only for the uncovered remainder.
        /// Wood and clay are never both charged beyond the due, and the two
        /// materials are never mixed beyond this explicit per-segment split.
        #[serde(default)]
        clay_segments: u32,
    },
    /// All affected pastures are replaced by these regions; occupancy is explicit.
    FenceDetailed {
        pastures: Vec<Vec<usize>>,
        occupancy: Vec<PastureOccupancy>,
        /// How many of the new segments (after free fence wood) the owner pays
        /// in clay instead of wood while A016 踏み粘土 is played. `0` means
        /// the default split: wood first, clay only for the uncovered remainder.
        #[serde(default)]
        clay_segments: u32,
    },
    Sow {
        plantings: Vec<Plant>,
        bake: u32,
    },
    /// Each owned baking improvement may be used once per baking action.
    SowDetailed {
        plantings: Vec<Plant>,
        baking: Vec<BakeAllocation>,
    },
    Cultivate {
        plow: Option<usize>,
        plantings: Vec<Plant>,
    },
    Buy {
        improvement: Improvement,
        instant_bake: u32,
    },
    BuyDetailed {
        improvement: Improvement,
        instant_baking: Vec<BakeAllocation>,
    },
    /// Full decision: explicit cost payment or a specific Fireplace exchange.
    BuyWithMode {
        improvement: Improvement,
        instant_baking: Vec<BakeAllocation>,
        mode: PurchaseMode,
    },
    Renovate {
        bonus_improvement: Option<Improvement>,
        instant_bake: u32,
        pastures: Vec<Vec<usize>>,
    },
    /// Explicit detail policy for the mandatory renovation followed by a
    /// distinct optional follow-up action on the correct card.
    RenovateDetailed {
        bonus_improvement: Option<Improvement>,
        instant_baking: Vec<BakeAllocation>,
        purchase_mode: PurchaseMode,
        pastures: Vec<Vec<usize>>,
        occupancy: Option<Vec<PastureOccupancy>>,
    },
    Animals(AnimalPlan),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub space: Space,
    pub detail: Detail,
}
/// Staged detail query for the active player: elementary parameters that are
/// individually legal right now. It is a *hint*, not a legality definition;
/// the engine still validates the complete action. Card lists come only from
/// the active player's own hand and the public improvement market.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailHints {
    pub plow_cells: Vec<usize>,
    pub room_cells: Vec<usize>,
    pub stable_cells: Vec<usize>,
    pub sow_fields: Vec<usize>,
    pub occupations: Vec<String>,
    pub minors: Vec<String>,
    pub improvements: Vec<Improvement>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimalLocation {
    Pet,
    Stable(usize),
    Pasture(u8),
    /// An animal kept on a played card's holding space.
    Card(String),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreeAction {
    ConvertCrop {
        good: Good,
        quantity: u32,
    },
    CookAnimal {
        animal: Animal,
        source: AnimalLocation,
        quantity: u32,
    },
    DiscardGood {
        good: Good,
        quantity: u32,
    },
    DiscardAnimal {
        animal: Animal,
        source: AnimalLocation,
        quantity: u32,
    },
    /// E086 檻作り (Pen Builder): place wood from the player's supply on the
    /// card, which turns it into capacity for twice as many animals.
    PlaceWoodOnCard {
        card_id: String,
        quantity: u32,
    },
    RearrangeAnimals {
        pasture: Vec<(u8, Option<Animal>, u32)>,
        stables: Vec<(usize, Animal)>,
        pet: Option<Animal>,
        /// Extra animals held in each unfenced stable beyond the first
        /// (`Cell::stable_extra`, raised by E012 家畜の寝床). Empty for saves
        /// written before multi-animal stables.
        #[serde(default)]
        stable_extras: Vec<(usize, u32)>,
        /// Final animal list of every card holding space. Must name each
        /// holding exactly once, like `pasture`.
        #[serde(default)]
        cards: Vec<CardAnimalState>,
    },
    /// A card-granted extra "sow" action (e.g. A073 農業用肥料).
    /// Planted through `engine::sow` without placing a worker;
    /// one granted `sow` is consumed from the actor's store.
    Sow {
        plantings: Vec<Plant>,
    },
    /// Execute a worker-free renovation granted by a card. E013 is a
    /// persistent permission; B128 consumes the one-shot grant created by its
    /// Major Improvement-space trigger.
    RenovateByCard {
        source_card: String,
    },
    /// Accept A037's optional post-renovation exchange.
    AfterRenovationExchange {
        source_card: String,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordedAction {
    Work {
        player: usize,
        action: Action,
        #[serde(default)]
        harvest_plans: Option<Vec<FeedingPlan>>,
        #[serde(default)]
        breeding_plans: Option<Vec<BreedingPlan>>,
    },
    Free {
        player: usize,
        action: FreeAction,
    },
    /// A pending decision was resolved (Issue #268 replay integrity).
    PendingResolution {
        player: usize,
        decision_id: u64,
        resolution: crate::pending::PendingResolution,
        /// Whether this resolution came from `resolve_pending_and_resume` (true)
        /// or `resolve_pending` (false). This distinguishes the two APIs for
        /// replay integrity (P1-1 fix).
        #[serde(default)]
        from_resume: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harvest_plans: Option<Vec<FeedingPlan>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        breeding_plans: Option<Vec<BreedingPlan>>,
    },
}

/// The card a play detail carries, if any. Used by the execute_work
/// entry gates (C032 張出便所's any-player precondition spans every play
/// path through this function).
fn detail_played_card_id(detail: &Detail) -> Option<&str> {
    match detail {
        Detail::PlayOccupation { card_id }
        | Detail::PlayOccupationWithRoundSpaces { card_id, .. }
        | Detail::PlayMinor { card_id }
        | Detail::PlayMinorWithRoundSpaces { card_id, .. }
        | Detail::PlayMinorChoice { card_id, .. }
        | Detail::GrowWithMinor { card_id } => Some(card_id),
        _ => None,
    }
}

pub(crate) fn is_bake_bread_detail(detail: &Detail) -> bool {
    match detail {
        Detail::Sow { bake, .. }
        | Detail::Buy {
            instant_bake: bake, ..
        }
        | Detail::Renovate {
            instant_bake: bake, ..
        } => *bake > 0,
        Detail::SowDetailed { baking, .. }
        | Detail::BuyDetailed {
            instant_baking: baking,
            ..
        }
        | Detail::BuyWithMode {
            instant_baking: baking,
            ..
        }
        | Detail::RenovateDetailed {
            instant_baking: baking,
            ..
        } => !baking.is_empty(),
        _ => false,
    }
}

fn group_occupied(used: &BTreeSet<Space>, players: usize) -> bool {
    used.iter().any(|s| s.additional_for(players))
}

pub(crate) fn can_sow(p: &Player) -> bool {
    p.farm
        .iter()
        .any(|c| matches!(c.tile, Tile::Field { crop: None, .. }))
        && (p.supply.grain > 0 || p.supply.vegetable > 0)
}
pub(crate) fn can_bake_bread(p: &Player) -> bool {
    can_bake(p)
}
pub(crate) fn can_buy_major_item(p: &Player, item: Improvement, market: &[Improvement]) -> bool {
    market.contains(&item)
        && (affordable(p, item)
            || item.is_cooking()
                && matches!(item, Improvement::Hearth4 | Improvement::Hearth5)
                && p.improvements
                    .iter()
                    .any(|c| matches!(c, Improvement::Fireplace2 | Improvement::Fireplace3)))
}
fn can_buy(p: &Player, market: &[Improvement]) -> bool {
    market.iter().any(|&i| can_buy_major_item(p, i, market))
}
fn major_cost(p: &Player, i: Improvement) -> Vec<(Good, u32)> {
    i.cost()
        .into_iter()
        .map(|(good, amount)| {
            (
                good,
                match good {
                    Good::Wood => amount.saturating_sub(p.improvement_wood_discount),
                    Good::Stone => {
                        let bonus = if p.major_stone_discount_by_rooms {
                            p.rooms().saturating_sub(2) as u32
                        } else {
                            0
                        };
                        amount.saturating_sub(p.stone_cost_discount.saturating_add(bonus))
                    }
                    _ => amount,
                },
            )
        })
        .collect()
}
fn payable_major_cost(p: &Player, i: Improvement) -> Option<BTreeMap<Good, u32>> {
    let base: BTreeMap<Good, u32> = major_cost(p, i).into_iter().collect();
    p.resolve_cost_with_substitutions(crate::model::CostSubstitutionScope::ImprovementCost, &base)
}
// Discounted affordability, shared with the detail policies so a space the
// engine considers legal (can_buy uses the same math) always admits a detail.
pub(crate) fn affordable(p: &Player, i: Improvement) -> bool {
    payable_major_cost(p, i).is_some()
}

impl Game {
    /// List currently executable alternative-action options for `player_id` when
    /// gaining `trigger` (e.g. C140 Minor Improvement -> Bake Bread).
    pub fn legal_alternative_actions(
        &self,
        player_id: usize,
        trigger: crate::alt_action_access::ActionSourceKind,
    ) -> Vec<crate::alt_action_access::AlternativeActionOption> {
        self.public
            .players
            .get(player_id)
            .map(|p| crate::alt_action_access::legal_alternative_actions(p, trigger))
            .unwrap_or_default()
    }

    /// Execute (or decline) an alternative action for `player_id` on `trigger`.
    pub fn execute_alternative_action(
        &mut self,
        player_id: usize,
        trigger: crate::alt_action_access::ActionSourceKind,
        chosen_rule_index: Option<usize>,
    ) -> Result<crate::alt_action_access::AlternativeActionOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::alt_action_access::execute_alternative_action(player, trigger, chosen_rule_index)
    }

    /// Check whether `player_id` can build `improvement` via `source` under active
    /// `MajorAccessRule`s, respecting supply availability and normal cost checks.
    pub fn can_build_major_with_minor_action(
        &self,
        player_id: usize,
        improvement: Improvement,
        source: crate::alt_action_access::ActionSourceKind,
    ) -> bool {
        self.public.players.get(player_id).is_some_and(|p| {
            crate::alt_action_access::can_build_major_with_minor_action(
                p,
                improvement,
                &self.public.improvement_market,
                source,
            )
        })
    }

    /// Enumerate legal occupation cost payment plans (including building-resource
    /// substitutions such as E060) for `player_id`.
    pub fn occupation_cost_substitution_plans(
        &self,
        player_id: usize,
        food_cost: u32,
    ) -> Vec<crate::alt_action_access::BuildingResourceSubstitutionPlan> {
        self.public
            .players
            .get(player_id)
            .map(|p| {
                crate::alt_action_access::enumerate_occupation_substitution_plans(p, food_cost)
            })
            .unwrap_or_default()
    }

    /// Validate and apply a [`crate::alt_action_access::BuildingResourceSubstitutionPlan`]
    /// to `player_id`'s supply.
    pub fn apply_occupation_cost_substitution(
        &mut self,
        player_id: usize,
        food_cost: u32,
        plan: &crate::alt_action_access::BuildingResourceSubstitutionPlan,
    ) -> Result<()> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::alt_action_access::apply_occupation_substitution_plan(player, food_cost, plan)
    }

    /// Apply post-placement card rewards identically in committed moves and
    /// harvest previews, before the space becomes occupied.
    ///
    /// All three triggers go through the phase dispatcher rather than the legacy
    /// `cards::*` hooks, so the event budget and per-card use limits apply on
    /// the production path too. The legacy functions stay for the equivalence
    /// tests: #266 requires staged migration, so the old path is kept as the
    /// differential reference rather than deleted.
    ///
    /// Returns the ChainStep where a pause occurred (if any) so the caller can
    /// record the correct resume position (Issue #268 P1-3).
    ///
    /// When `allow_pause` is false (one-shot `apply` API), ChooseTriggerOrder
    /// pauses are disabled in the post-work chain so the one-shot path never
    /// encounters a pause it cannot represent. When `allow_pause` is true
    /// (`apply_with_plans`), pauses are enabled and propagated to the engine
    /// for the full resume contract.
    fn apply_post_work_card_effects(
        &mut self,
        player: usize,
        action: &Action,
        previous: &Player,
        allow_pause: bool,
        // t_128d1f02: PRE-action public accumulation snapshots, taken by
        // the caller on the pre-action `self` clone (this method runs on
        // the post-action `next` copy). Accumulation spaces pay out
        // everything they hold, so a space's pre-count equals the amount
        // the action took from it and the tier cards can compare against
        // it without a per-action goods ledger.
        previous_accumulations: &std::collections::BTreeMap<Space, u32>,
        previous_animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    ) -> std::result::Result<(Transition, Option<crate::pending::ChainStep>), String> {
        // No cards means no card effects; skip the dispatch entirely so the
        // cardless hot path keeps its Step 2 cost.
        if !self.card_set.enabled() {
            return Ok((Transition::Completed, None));
        }
        // Optional `operation: renovate` on a card played by this action
        // (e.g., A013 Renovation Company). Runs BEFORE `AfterClayConstruction`
        // so confirming the renovation lets `renovation_qualifies` see
        // `previous.house != player.house` and fire all `AfterRenovation*`
        // triggers (D081, B016, B134, A120, etc.).
        if previous.played_cards.len() < self.public.players[player].played_cards.len() {
            let played = self.public.players[player].played_cards.clone();
            for (card_index, card_id) in played.iter().enumerate().skip(previous.played_cards.len())
            {
                let Some(card) = self.card_set.definition(card_id) else {
                    continue;
                };
                for (effect_index, effect) in card.effects.iter().enumerate() {
                    if let crate::cards::CardEffect::OnPlayRenovate {
                        cost,
                        optional: true,
                        target_house,
                    } = effect
                    {
                        if can_renovate_with_cost(
                            &self.public.players[player],
                            *cost,
                            *target_house,
                        ) {
                            let decision = crate::pending::PendingDecision::new(
                                0,
                                player,
                                crate::pending::PendingKind::Renovate {
                                    source_card: card_id.clone(),
                                    cost: *cost,
                                    target_house: *target_house,
                                },
                                String::new(),
                                serde_json::json!({
                                    "card_index": card_index,
                                    "effect_index": effect_index,
                                    "phase": "After",
                                }),
                            );
                            return Ok((
                                Transition::Paused(Box::new(decision)),
                                Some(crate::pending::ChainStep::AfterCardPlay),
                            ));
                        }
                    }
                }
            }
        }
        if is_bake_bread_detail(&action.detail) {
            let result = crate::card_events::dispatch_after_bake_bread(
                &self.card_set,
                player,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                &self.public.used,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause,
            )?;
            if let Transition::Paused(_) = result {
                return Ok((result, Some(crate::pending::ChainStep::AfterBakeBread)));
            }
        }
        // Bake trigger: only when this action actually baked bread, matching
        // cards::after_harvest_baking's own gate (round >= 2, harvest round).
        if is_bake_bread_detail(&action.detail) {
            let result = crate::card_events::dispatch_after_harvest_bake_with_accumulations(
                &self.card_set,
                player,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                &self.public.used,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
            )?;
            if let Transition::Paused(_) = result {
                return Ok((result, Some(crate::pending::ChainStep::AfterHarvestBake)));
            }
        }
        // Clay-construction trigger: `previous` is the pre-action player, so a
        // longer improvements list means this action bought one.
        let bought = if previous.improvements.len() < self.public.players[player].improvements.len()
        {
            self.public.players[player].improvements.last().copied()
        } else {
            None
        };
        let result = crate::card_events::dispatch_after_clay_construction_with_accumulations(
            &self.card_set,
            player,
            previous,
            bought,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
            allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
        )?;
        if let Transition::Paused(_) = result {
            return Ok((
                result,
                Some(crate::pending::ChainStep::AfterClayConstruction),
            ));
        }
        // Worker trigger: AfterWorkerGain and AfterWorkerGainIfUsed, in the
        // active player's played_cards order.
        let sow_detail = if matches!(
            action.space,
            Space::GrainSeeds
                | Space::VegetableSeeds
                | Space::GrainUtilization
                | Space::Cultivation
                | Space::Farmland
                | Space::FarmExpansion
        ) {
            Some(action.detail.clone())
        } else {
            None
        };
        let result =
            crate::card_events::dispatch_after_worker_with_board_context_and_accumulations(
                &self.card_set,
                player,
                action.space,
                sow_detail,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                self.public.start_player,
                &self.public.used,
                &self.public.used_by_player,
                self.config.players,
                self.config.additional_action_space_enabled,
                &mut self.public.accumulations,
                &self.public.animal_accumulations,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &mut self.public.card_uses_game,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
                &mut self.public.well_food_schedule,
                Some(previous.clone()),
                // t_128d1f02 pre-placement snapshots: the caller passes the
                // PRE-action public accumulations (this method runs on the
                // post-action clone), so the accumulation-count tier cards
                // (A103/A107/A146/B162/D140/D143/D146/E055) can compare what was
                // standing before the action took it. The worker ordinal is the
                // just-placed worker's position among this player's workers this
                // round. This dispatch precedes `commit_worker_placement`.
                Some(previous_accumulations),
                Some(previous_animal_accumulations),
                self.public.workers_placed[player] + 1,
                action_accommodated_all_accumulated_animals(action),
            )?;
        if let Transition::Paused(_) = result {
            return Ok((result, Some(crate::pending::ChainStep::AfterWorker)));
        }
        Ok((Transition::Completed, None))
    }

    /// Spaces that exist on the board for the current mode/round, before the
    /// unused/extra-exclusivity and per-space rule filters are applied.
    fn space_pool(&self) -> Vec<Space> {
        let players = self.config.players;
        let mut list = Space::regular_for(players);
        if self.card_set.enabled() {
            list.push(Space::Lessons);
            if players >= 3 {
                list.push(Space::ExtraLessons);
            }
        }
        list.extend(self.public.revealed.iter().copied().map(Space::from));
        if self.config.additional_action_space_enabled {
            list.extend(Space::extra_for(players));
        }
        list
    }

    /// Structurally available spaces: revealed, unused, and not blocked by the
    /// mutually exclusive extra-space rule. This deliberately ignores whether a
    /// candidate generator can produce a detail, so the rule engine accepts
    /// every legal detail, including ones the default policies would never
    /// propose. Detail-level legality is enforced by `execute_work` and the
    /// final `validate` invariant check in the transactional apply path.
    pub fn available_spaces(&self) -> Vec<Space> {
        if self.public.finished || self.pending.is_some() {
            return vec![];
        }
        self.available_spaces_for_resume()
    }

    /// Same space filter as [`Self::available_spaces`] but WITHOUT the
    /// `pending.is_some()` short-circuit. The resume legality re-check runs
    /// while the decision is still stored, so it needs the revealed/unused/
    /// mutual-exclusion filter on its own (Issue #268 R2-P1-1).
    pub(crate) fn available_spaces_for_resume(&self) -> Vec<Space> {
        if self.public.finished {
            return vec![];
        }
        let players = self.config.players;
        let mut list = self.space_pool();
        list.retain(|&s| {
            !self.public.used.contains(&s)
                && !(s.additional_for(players) && group_occupied(&self.public.used, players))
        });
        list
    }

    /// Candidate-narrowed listing used by AI policies. It is a subset of
    /// `available_spaces` and must not be used to define legal action sets.
    pub fn legal_spaces(&self) -> Vec<Space> {
        if self.public.finished {
            return vec![];
        }
        let me = &self.public.players[self.public.active_player];
        let players = self.config.players;
        // D050 対外援助 (Foreign Aid): rounds 12-14 action spaces are
        // unusable for the owner — no candidates at all (the execute_work
        // gate stays fail-closed for non-policy callers).
        if (12..=14).contains(&self.public.round)
            && self.player_has_passive(
                self.public.active_player,
                crate::cards::PassiveRule::BlockedRounds12to14,
            )
        {
            return vec![];
        }
        // E155 空想家 (Visionary): the conditional family-growth ban is
        // live state (round + other players' family sizes).
        let visionary_blocks = self.visionary_blocks_growth(self.public.active_player);
        let mut list = self.available_spaces();
        let hand = &self.cards.hands[self.public.active_player];
        let own_cards = hand
            .iter()
            .filter_map(|id| self.card_set.definition(id))
            .collect::<Vec<_>>();
        let occupations = me
            .played_cards
            .iter()
            .filter(|id| {
                self.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
            })
            .count();
        let can_minor = own_cards.iter().any(|c| {
            c.kind == crate::cards::CardKind::MinorImprovement
                && crate::cards::can_play(&self.card_set, c, me, self.public.round, 0)
                // C032 張出便所: the any-player 5+-card precondition is
                // engine-level (execute_work gate); mirror it here so the
                // AI candidate list agrees.
                && !(c.id == "C032"
                    && self
                        .public
                        .players
                        .iter()
                        .any(|q| q.played_cards.len() >= 5))
        });
        // Check for A025 (Bassinet) and A026 (Sleeping Corner) passive effects.
        let has_bassinet = self.player_has_passive(
            self.public.active_player,
            crate::cards::PassiveRule::BassinetFirstOccupied,
        );
        // A025 Bassinet: at most one space per round — the first
        // non-accumulating space used CHRONOLOGICALLY this work phase, while
        // it is occupied by exactly one person. The owner may enter that space
        // even though it is already used.
        let bassinet_target = if has_bassinet && !me.bassinet_first_occupied_used {
            self.bassinet_first_shared_space(self.public.active_player)
        } else {
            None
        };
        // A026 Sleeping Corner: either "Wish for Children" space —
        // FamilyGrowthWithRoom ("Basic Wish for Children", room required) or
        // FamilyGrowthNoRoom ("Urgent Wish for Children", no room required;
        // BGA Bug #69857). ModestFamilyGrowth is an engine-specific extension
        // space and remains excluded. The single occupant must be ANOTHER
        // player (occupied_by_others: true) — re-entering a space the owner's
        // own worker occupies is the base rule's double use.
        let sleeping_corner_space = |space: Space| {
            me.has_sleeping_corner
                && matches!(
                    space,
                    Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom
                )
                && self
                    .public
                    .space_occupants
                    .get(&space)
                    .copied()
                    .unwrap_or(0)
                    == 1
                && self.public.space_occupant_owner.get(&space).copied()
                    != Some(self.public.active_player)
        };
        // Already-used spaces this player may still enter this round via A025/A026.
        if let Some(target) = bassinet_target {
            if !list.contains(&target) {
                list.push(target);
            }
        }
        for target in [Space::FamilyGrowthWithRoom, Space::FamilyGrowthNoRoom] {
            if sleeping_corner_space(target) && !list.contains(&target) {
                list.push(target);
            }
        }
        // B151 小百姓: every USED space except the Meeting Place is enterable
        // while the owner lives in a 2-room wooden house — add them back so
        // the AI candidates see them (the apply gate accepts them through
        // `passive_shared_space_allowed`).
        let little_peasant_open = self.little_peasant_active(self.public.active_player);
        if little_peasant_open {
            for s in self.space_pool() {
                if s != Space::MeetingPlace
                    && self.public.used.contains(&s)
                    && !(s.additional_for(players) && group_occupied(&self.public.used, players))
                    && !list.contains(&s)
                {
                    list.push(s);
                }
            }
        }
        list.retain(|&s| {
            let occupied = self.public.space_occupants.get(&s).copied().unwrap_or(0);
            let is_accumulating = s.accumulation_for(players).is_some();
            // A025 Bassinet: only the first qualifying space is enterable.
            let bassinet_allows = Some(s) == bassinet_target && !is_accumulating && occupied == 1;
            // A026 Sleeping Corner: either Wish-for-Children space with one other occupant.
            let sleeping_corner_allows = sleeping_corner_space(s);
            // B151 小百姓: any used space except the Meeting Place.
            let little_peasant_allows = little_peasant_open && s != Space::MeetingPlace;
            if (self.public.used.contains(&s)
                && !bassinet_allows
                && !sleeping_corner_allows
                && !little_peasant_allows)
                || s.additional_for(players) && group_occupied(&self.public.used, players)
            {
                return false;
            }
            match s {
                Space::Farmland => available_field(me),
                Space::FarmExpansion => can_build(me),
                Space::Fencing => can_fence(me),
                Space::GrainUtilization => can_sow(me) || can_bake(me),
                Space::MajorImprovement => {
                    can_buy(me, &self.public.improvement_market) || can_minor
                }
                Space::Lessons => own_cards.iter().any(|c| {
                    c.kind == crate::cards::CardKind::Occupation
                        && crate::cards::can_play(
                            &self.card_set,
                            c,
                            me,
                            self.public.round,
                            u32::from(occupations > 0),
                        )
                }),
                Space::ExtraLessons => {
                    let fee = if players == 3 || occupations >= 2 {
                        2
                    } else {
                        1
                    };
                    own_cards.iter().any(|c| {
                        c.kind == crate::cards::CardKind::Occupation
                            && crate::cards::can_play(&self.card_set, c, me, self.public.round, fee)
                    })
                }
                // Growth spaces keep the original three-way gate: E155, the
                // five-person cap, and a free housing slot. The slot test is
                // the shared `Player::has_room_for_family_growth` (printed
                // rooms + B010 extra housing + A085 Homekeeper capacity), the
                // same expression `Player::grow_family` enforces.
                Space::FamilyGrowthWithRoom => {
                    !visionary_blocks && me.family < 5 && me.has_room_for_family_growth()
                }
                // E155 空想家: the growth ban covers the no-room growth too.
                Space::FamilyGrowthNoRoom => !visionary_blocks && me.family < 5,
                Space::ModestFamilyGrowth => {
                    !visionary_blocks
                        && self.public.round >= 5
                        && me.family < 5
                        && me.has_room_for_family_growth()
                }
                Space::Cultivation => available_field(me) || can_sow(me),
                Space::HouseRedevelopment | Space::FarmRedevelopment => {
                    // B033 暖炉: the owner can no longer renovate.
                    can_renovate(me)
                        && !self.player_has_passive(
                            self.public.active_player,
                            crate::cards::PassiveRule::NoRenovation,
                        )
                }
                _ => true,
            }
        });
        list
    }

    /// A025 Bassinet: the single space this player may enter this round —
    /// the first non-accumulating space used CHRONOLOGICALLY in the work
    /// phase (recorded in [`PublicState::first_non_accum_space_used`]), while
    /// it is occupied by exactly one person. Returns `None` when the player
    /// has no Bassinet, already used the ability this round, no
    /// non-accumulating space has been used yet, or that space no longer
    /// holds exactly one person (a later-used space can never qualify: only
    /// the first one is covered).
    fn bassinet_first_shared_space(&self, player: usize) -> Option<Space> {
        let me = &self.public.players[player];
        let has_bassinet = me.played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::BassinetFirstOccupied
                        }
                    )
                })
            })
        });
        if !has_bassinet || me.bassinet_first_occupied_used {
            return None;
        }
        let first = self.public.first_non_accum_space_used?;
        // Defensive: the recorder only stores non-accumulating spaces, but a
        // hand-built state (or an old save migrated by `serde(default)`) must
        // never turn an accumulating space into a share target.
        if first.accumulation_for(self.config.players).is_some() {
            return None;
        }
        // Family growth spaces hold the parent worker PLUS the newborn person
        // token (2 people total), so they never satisfy "occupied by only 1
        // person" (printed card / Compendium v4.1).
        if matches!(
            first,
            Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom | Space::ModestFamilyGrowth
        ) {
            return None;
        }
        // The occupant must be ANOTHER player: the Bassinet covers a space
        // "occupied by exactly one other player"; the owner's own first
        // placement can never qualify (official text: 他のプレイヤーが1人で
        // 使っている場合). Merge note (#811): main's self-share rejection
        // and this branch's family-growth exclusion both apply.
        if self
            .public
            .space_occupant_owner
            .get(&first)
            .copied()
            .is_some_and(|owner| owner == player)
        {
            return None;
        }
        let occupied = self
            .public
            .space_occupants
            .get(&first)
            .copied()
            .unwrap_or(0);
        (occupied == 1).then_some(first)
    }

    /// Whether `player` holds a played card granting `rule` (A025 Bassinet).
    fn player_has_passive(&self, player: usize, rule: crate::cards::PassiveRule) -> bool {
        self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|c| {
                c.effects.iter().any(|e| {
                    matches!(
                        e,
                        crate::cards::CardEffect::Passive { rule: r } if *r == rule
                    )
                })
            })
        })
    }

    /// E155 空想家 (Visionary): true when the owner's family growth is
    /// blocked — the passive is held, the round is 11 or earlier, and at
    /// least one OTHER player still lives at the starting family size
    /// (2). From round 12 the printed ban is over; once every other
    /// player has grown (family > 2) the escape clause lifts it early.
    fn visionary_blocks_growth(&self, player: usize) -> bool {
        if !self.player_has_passive(
            player,
            crate::cards::PassiveRule::BlockedFamilyGrowthUntilRound11,
        ) {
            return false;
        }
        if self.public.round >= 12 {
            return false;
        }
        !self
            .public
            .players
            .iter()
            .enumerate()
            .all(|(i, q)| i == player || q.family > 2)
    }

    /// A025 Bassinet bookkeeping shared by EVERY worker-placement commit site
    /// (`apply_with_plans_impl`, `preview_harvest`, `resume_post_work`): if
    /// this placement enters an already-used space through the Bassinet
    /// exception, consume the once-per-round ability. Must run BEFORE
    // [`Self::commit_worker_placement`] increments the occupant count — the
    /// exception requires exactly one occupant BEFORE the sharer arrives.
    pub(crate) fn consume_bassinet_share(&mut self, player: usize, space: Space) {
        if self.public.players[player].bassinet_first_occupied_used {
            return;
        }
        if !self.player_has_passive(player, crate::cards::PassiveRule::BassinetFirstOccupied) {
            return;
        }
        let occupied = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0);
        if occupied != 1 || space.accumulation_for(self.config.players).is_some() {
            return;
        }
        if Some(space) != self.bassinet_first_shared_space(player) {
            return;
        }
        self.public.players[player].bassinet_first_occupied_used = true;
    }

    /// Space/worker bookkeeping shared by every worker-placement commit site
    /// (`apply_with_plans_impl`, `preview_harvest`, `resume_post_work`) so the
    /// round's chronological first-non-accumulating-space record (A025), the
    /// occupant count (A025/A026) and the used set can never drift between
    /// paths.
    pub(crate) fn commit_worker_placement(&mut self, player: usize, space: Space) {
        if self.public.first_non_accum_space_used.is_none()
            && space.accumulation_for(self.config.players).is_none()
        {
            self.public.first_non_accum_space_used = Some(space);
        }
        self.public.used.insert(space);
        if self.public.used_by_player.len() <= player {
            self.public
                .used_by_player
                .resize_with(player + 1, BTreeSet::new);
        }
        self.public.used_by_player[player].insert(space);
        // A161 checks whether THIS card owner, rather than any opponent, has
        // already used a same-good accumulation space in the current work
        // phase. Keep the history only while that effect is relevant so
        // cardless/other-card state hashes remain byte-identical. On the
        // placement where A161 is first played, seed the history from the
        // already-recorded first owners before adding this current space.
        let tracks_work_phase_spaces = self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
                    )
                })
            })
        });
        if tracks_work_phase_spaces {
            let prior_spaces = self
                .public
                .space_occupant_owner
                .iter()
                .filter_map(|(used_space, owner)| (*owner == player).then_some(*used_space))
                .collect::<Vec<_>>();
            let player_state = &mut self.public.players[player];
            player_state.work_phase_used_spaces.extend(prior_spaces);
            player_state.work_phase_used_spaces.insert(space);
        }
        // First-occupant identity (A025/A026): the sharer must be a different
        // player, so record WHO placed first. Kept when later placements land
        // (`or_insert`), cleared with the counts at round start.
        self.public
            .space_occupant_owner
            .entry(space)
            .or_insert(player);
        self.public
            .space_occupant_players
            .entry(space)
            .or_default()
            .push(player);
        *self.public.space_occupants.entry(space).or_default() += 1;
        self.public.workers_placed[player] += 1;
    }

    /// Whether `player` may place on an already-used `space` via A025 Bassinet
    /// (first non-accumulating single-occupant space, once per round) or A026
    /// Sleeping Corner (the Wish-for-Children space with one occupant).
    /// Shared by `legal_spaces`, the apply gate and `preview_harvest` so every
    /// entry point agrees.
    pub(crate) fn passive_shared_space_allowed(&self, player: usize, space: Space) -> bool {
        // B151 小百姓 (Little Peasant): every action space EXCEPT the Meeting
        // Place counts as unoccupied for the owner while they live in a
        // 2-room wooden house — no exactly-one-occupant condition (unlike
        // A025/A026 below). The additional-space mutual-exclusion rule stays
        // engine-level data and is enforced separately by every caller, so
        // it is not part of this gate.
        if space != Space::MeetingPlace && self.little_peasant_active(player) {
            return true;
        }
        let me = &self.public.players[player];
        let occupied = self
            .public
            .space_occupants
            .get(&space)
            .copied()
            .unwrap_or(0);
        if occupied != 1 {
            return false;
        }
        // A026 Sleeping Corner: either Wish-for-Children space occupied by one
        // OTHER player (self-share is rejected).
        if me.has_sleeping_corner
            && matches!(
                space,
                Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom
            )
            && self.public.space_occupant_owner.get(&space).copied() != Some(player)
        {
            return true;
        }
        // A025 Bassinet: allows sharing the first non-accumulating space
        // occupied by 1 person of ANY player (including self-share), excluding
        // family growth spaces where the newborn counts as a 2nd person.
        self.player_has_passive(player, crate::cards::PassiveRule::BassinetFirstOccupied)
            && !me.bassinet_first_occupied_used
            && space.accumulation_for(self.config.players).is_none()
            && Some(space) == self.bassinet_first_shared_space(player)
    }

    /// B151 小百姓 (Little Peasant): true when `player` owns the card and
    /// lives in a 2-room wooden house — the live condition of the printed
    /// occupancy rule. The Meeting Place exception is checked by the callers.
    fn little_peasant_active(&self, player: usize) -> bool {
        let me = &self.public.players[player];
        me.house == House::Wood
            && me.rooms() == 2
            && self.player_has_passive(
                player,
                crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace,
            )
    }

    /// B054 肥料運搬車 (Tumbrel): dispatch the after-sow trigger for the
    /// player who just resolved a Sow (`card_events::dispatch_after_sow`).
    /// Called by the engine's sow sites (GrainUtilization / Cultivation) right
    /// after `engine::sow` succeeded with at least one planting.
    fn dispatch_after_sow(&mut self, player: usize) -> Result<()> {
        crate::card_events::dispatch_after_sow_with_accumulations(
            &self.card_set,
            player,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// C084 ライ麦飼料 family (A084/C084/D167): dispatch the round-end
    /// trigger for every player (`card_events::dispatch_round_end`). Called by
    /// `next_worker_or_round` after the harvest (if any) resolved and before
    /// the round counter advances; each card's own condition (non-harvest
    /// rounds only) gates whether anything happens.
    fn dispatch_round_end(&mut self) -> Result<()> {
        crate::card_events::dispatch_round_end_with_accumulations(
            &self.card_set,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// B049 天秤 (Scales): dispatch after-placement triggers when `player`
    /// places a Major Improvement via `buy_improvement`.
    fn dispatch_after_major_improvement_placed(&mut self, player: usize) -> Result<()> {
        if !self.card_set.enabled() {
            return Ok(());
        }
        crate::card_events::dispatch_after_major_improvement_placed(
            &self.card_set,
            player,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// B117 情報屋 / B160 飲み屋の亭主: dispatch the end-of-work-phase trigger
    /// for every player (`card_events::dispatch_work_phase_end`). Called by
    /// `next_worker_or_round` once the round's quota is filled, before the
    /// harvest begins.
    pub(crate) fn dispatch_work_phase_end(&mut self) -> Result<()> {
        crate::card_events::dispatch_work_phase_end_with_accumulations(
            &self.card_set,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )?;
        Ok(())
    }

    /// One-shot transactional apply that CANNOT represent a card-effect
    /// interrupt.
    ///
    /// Contract (Issue #268 / R2-P0-2): if the action's post-work card chain
    /// would pause on an Interrupt-phase choice, the call returns a precise
    /// `Err` and the game state is left byte-for-byte unchanged (the pause is
    /// detected on a working clone before any commit). Callers that must
    /// support interrupts use [`Self::apply_with_plans`] and then
    /// `Game::resolve_pending_and_resume`.
    pub fn apply(&mut self, action: Action) -> Result<()> {
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        self.apply_with_harvest_policy(action, &SimpleHarvestDetails)
    }

    /// フィールド獲得イベント（after_field_gained / after_field_plowed）をディスパッチし、
    /// リスンエフェクトを発火する。プレイ中カード効果および耕耘アクション解決から呼ばれる。
    /// `fields_gained` は当イベントで新規に配置した畑タイル枚数で、`DispatchContext::
    /// fields_gained_this_event` 経由でエフェクトに渡される。`is_plow` が true なら
    /// 耕耘に限定した `after_field_plowed` サイトも発火する。
    ///
    /// この一発適用パスでは割り込み（Pending）を表現できないため、一時停止するエフェクトが
    /// あれば `Err` を返す（Issue #268 / R2-P0-2 と同様）。
    pub fn dispatch_field_gained(
        &mut self,
        player: usize,
        fields_gained: u32,
        is_plow: bool,
    ) -> Result<()> {
        let all_players = self.public.players.clone();
        let mut _card_uses_game = BTreeMap::new();
        let mut ctx = DispatchContext {
            card_set: &self.card_set,
            player: &mut self.public.players[player],
            cards: &mut self.cards,
            card_accumulations: &mut self.public.card_accumulations,
            improvement_market: &mut self.public.improvement_market,
            delayed_well: &mut self.delayed_well,
            round: self.public.round,
            start_player: self.public.start_player,
            used_spaces: &self.public.used,
            accumulations: None,
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget: &mut self.event_budget,
            card_uses: &mut self.public.card_uses,
            card_uses_game: &mut _card_uses_game,
            card_use_limits: &self.card_use_limits,
            pending: &mut self.pending,
            actor: player,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
            fields_gained_this_event: 0,
            space_occupant_players: None,
        };
        let transition =
            dispatch_field_gained(&mut ctx, player, fields_gained, is_plow, &all_players)?;
        if let crate::pending::Transition::Paused(_) = transition {
            return Err("field gain decision must resolve immediately".into());
        }
        Ok(())
    }

    /// Apply a worker action while exposing card and round-start decisions to
    /// the caller. Resolve a returned pause with `resolve_pending_and_resume`.
    pub fn apply_with_decisions(&mut self, action: Action) -> Result<Transition> {
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        self.apply_with_plans(action, None, None, &SimpleHarvestDetails)
    }
    /// One-shot apply with an explicit harvest policy. Same interrupt contract
    /// as [`Self::apply`]: a pause is rejected with a precise `Err` and no
    /// state change.
    pub fn apply_with_harvest_policy(
        &mut self,
        action: Action,
        policy: &dyn HarvestDetailPolicy,
    ) -> Result<()> {
        self.apply_with_plans_impl(action, None, None, policy, false)
            .map(|_| ())
    }

    /// Read-only, transactional validation using the exact same engine path as
    /// `apply`. Human input and AI selections share this validator; it never
    /// modifies `self` and rejects illegal details before any state change.
    pub fn validate_action(&self, action: &Action) -> Result<()> {
        let mut probe = self.search_clone();
        probe
            .apply_with_plans(action.clone(), None, None, &SimpleHarvestDetails)
            .map(|_| ())
    }

    /// Staged detail query for the active player. See [`DetailHints`].
    pub fn detail_hints(&self, space: Space) -> DetailHints {
        use crate::cards::CardKind;
        let active = self.public.active_player;
        let me = &self.public.players[active];
        let mut hints = DetailHints::default();
        let plow_legal = |i: usize| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && (me.fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(me.farm[j].tile, Tile::Field { .. })))
        };
        let room_legal = |i: usize| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && neighbors(i)
                    .iter()
                    .any(|&j| matches!(me.farm[j].tile, Tile::Room))
        };
        if matches!(space, Space::Farmland | Space::Cultivation) {
            hints.plow_cells = (0..FARM_CELLS).filter(|&i| plow_legal(i)).collect();
        }
        if matches!(space, Space::FarmExpansion) {
            hints.room_cells = (0..FARM_CELLS).filter(|&i| room_legal(i)).collect();
            hints.stable_cells = (0..FARM_CELLS)
                .filter(|&i| stable_site_available(me, i))
                .collect();
        }
        if matches!(space, Space::GrainUtilization | Space::Cultivation) {
            hints.sow_fields = (0..FARM_CELLS)
                .filter(|&i| {
                    matches!(
                        me.farm[i].tile,
                        Tile::Field {
                            crop: None,
                            remaining: 0
                        }
                    )
                })
                .collect();
        }
        let occupations = me
            .played_cards
            .iter()
            .filter(|id| {
                self.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .count();
        let hand = &self.cards.hands[active];
        let playable = |kind: CardKind, fee: u32| -> Vec<String> {
            hand.iter()
                .filter(|id| {
                    self.card_set.definition(id).is_some_and(|card| {
                        card.kind == kind
                            && crate::cards::can_play(
                                &self.card_set,
                                card,
                                me,
                                self.public.round,
                                fee,
                            )
                    })
                })
                .cloned()
                .collect()
        };
        match space {
            Space::Lessons => {
                hints.occupations = playable(CardKind::Occupation, u32::from(occupations > 0));
            }
            Space::ExtraLessons => {
                let fee = if self.config.players == 3 || occupations >= 2 {
                    2
                } else {
                    1
                };
                hints.occupations = playable(CardKind::Occupation, fee);
            }
            Space::MajorImprovement => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
                hints.improvements = self
                    .public
                    .improvement_market
                    .iter()
                    .copied()
                    .filter(|&i| {
                        affordable(me, i)
                            || i.is_cooking()
                                && matches!(i, Improvement::Hearth4 | Improvement::Hearth5)
                                && me.improvements.iter().any(|c| {
                                    matches!(c, Improvement::Fireplace2 | Improvement::Fireplace3)
                                })
                    })
                    .collect();
            }
            Space::MeetingPlace | Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                hints.minors = playable(CardKind::MinorImprovement, 0);
            }
            _ => {}
        }
        hints
    }

    /// Bounded, read-only fencing suggestions for the active player. It does
    /// not enumerate every connected subset: it offers single- and two-cell
    /// new pastures, one-cell extensions of existing pastures, and the
    /// deterministic splits the default policy already finds. The engine still
    /// validates any submitted construction.
    pub fn fence_hints(&self) -> crate::hints::FenceHints {
        use crate::hints::{FenceHints, FenceProposal};
        let p = &self.public.players[self.public.active_player];
        let free = p.free_fence_wood;
        let budget = p.fence_material_budget();
        let remaining = 15usize.saturating_sub(p.fences.len());
        let mut proposals: Vec<FenceProposal> = Vec::new();
        let mut extendable = BTreeSet::new();
        for pasture in &p.pastures {
            for &cell in &pasture.cells {
                for adj in neighbors(cell) {
                    if matches!(p.farm[adj].tile, Tile::Empty) {
                        extendable.insert(adj);
                    }
                }
            }
        }
        let touches_existing = |region: &[usize]| {
            region.iter().any(|&i| {
                neighbors(i)
                    .iter()
                    .any(|&j| matches!(p.farm[j].tile, Tile::Pasture { .. }))
            })
        };
        // Splits first: they are rare but important, so never crowd them out.
        if let Some(regions) = split_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, None, "split") {
                proposals.push(proposal);
            }
        }
        if let Some((regions, occupancy)) = split_occupied_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, Some(occupancy), "split") {
                proposals.push(proposal);
            }
        } else if let Some((regions, occupancy)) = general_split_candidate(p) {
            if let Some(proposal) = fence_proposal(p, budget, regions, Some(occupancy), "split") {
                proposals.push(proposal);
            }
        }
        // Two-cell new pastures: guarantee multi-cell shapes are visible even
        // when there are many single-cell options.
        let mut multi = 0usize;
        for a in 0..FARM_CELLS {
            if multi >= 8 {
                break;
            }
            if !matches!(p.farm[a].tile, Tile::Empty) {
                continue;
            }
            for b in neighbors(a) {
                if multi >= 8 {
                    break;
                }
                if b < a || !matches!(p.farm[b].tile, Tile::Empty) {
                    continue;
                }
                if !p.pastures.is_empty() && !touches_existing(&[a, b]) {
                    continue;
                }
                if let Some(proposal) = fence_proposal(p, budget, vec![vec![a, b]], None, "new") {
                    proposals.push(proposal);
                    multi += 1;
                }
            }
        }
        // Single-cell new pastures, bounded so the dialog stays readable.
        let mut singles = 0usize;
        for i in 0..FARM_CELLS {
            if singles >= 8 {
                break;
            }
            if !matches!(p.farm[i].tile, Tile::Empty) {
                continue;
            }
            if !p.pastures.is_empty() && !touches_existing(&[i]) {
                continue;
            }
            if let Some(proposal) = fence_proposal(p, budget, vec![vec![i]], None, "new") {
                proposals.push(proposal);
                singles += 1;
            }
        }
        FenceHints {
            available_wood: p.supply.wood,
            free_fence_wood: free,
            remaining_segments: remaining,
            extendable_cells: extendable.into_iter().collect(),
            proposals,
        }
    }

    /// Full transactional apply that CAN report a card-effect interrupt.
    ///
    /// Contract (Issue #268): a work action whose post-work card chain hits an
    /// Interrupt-phase choice returns [`Transition::Paused`]; the mid-action
    /// state is committed and the decision (with its typed continuation) is
    /// stored in `Game::pending`. The caller completes the action with
    /// `Game::resolve_pending_and_resume`.
    pub(crate) fn apply_with_plans(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
    ) -> std::result::Result<Transition, String> {
        self.apply_with_plans_impl(action, forced, forced_breeding, policy, true)
    }

    /// Shared implementation of the transactional apply. `allow_pause` selects
    /// the interrupt contract: when `true` a pause is committed and returned
    /// (the full API); when `false` a pause is rejected with a precise `Err`
    /// BEFORE any state is committed, leaving the game untouched (the one-shot
    /// `apply`/`apply_with_harvest_policy` API, which cannot represent a paused
    /// state). See [`Self::apply`].
    fn apply_with_plans_impl(
        &mut self,
        action: Action,
        forced: Option<Vec<FeedingPlan>>,
        forced_breeding: Option<Vec<BreedingPlan>>,
        policy: &dyn HarvestDetailPolicy,
        allow_pause: bool,
    ) -> std::result::Result<Transition, String> {
        let player = self.public.active_player;
        if !self.available_spaces().contains(&action.space)
            && !self.passive_shared_space_allowed(player, action.space)
        {
            return Err(format!("illegal space {:?}", action.space));
        }
        let mut next = self.clone();
        let record = self.record_events;
        let before = if record {
            self.state_hash()
        } else {
            String::new()
        };
        // The event budget guards against unbounded effect chains WITHIN one
        // action, so each action starts from the full budget again.
        next.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        // Before-work card triggers (e.g., D017 Drill Harrow: optional plow before
        // unconditional Sow). Runs BEFORE `execute_work` so the action sees the
        // modified board/supply after resolution.
        if next.card_set.enabled() {
            if let Some((before_decision, next_card_index)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &action,
                    &next.public.players,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    0,
                )?
            {
                if !allow_pause {
                    let Some(default) = before_decision.kind.default_resolution() else {
                        return Err(
                            "action paused on a pending decision; apply cannot represent an                              interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                                .into(),
                        );
                    };
                    self.commit_before_work_pause_decision(
                        next,
                        Box::new(before_decision),
                        player,
                        &action,
                        &forced,
                        &forced_breeding,
                        next_card_index,
                        before,
                        record,
                    )?;
                    let mut transition = self.resolve_pending_and_resume(default)?;
                    for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                        let Transition::Paused(ref second) = transition else {
                            return Ok(transition);
                        };
                        let Some(next_default) = second.kind.default_resolution() else {
                            return Err(
                                "action paused on a pending decision; apply cannot represent an                                  interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                                    .into(),
                            );
                        };
                        transition = self.resolve_pending_and_resume(next_default)?;
                    }
                    return Err("headless default resolution did not converge".into());
                }
                return self.commit_before_work_pause_decision(
                    next,
                    Box::new(before_decision),
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    next_card_index,
                    before,
                    record,
                );
            }
        }
        let before_transition = if is_bake_bread_detail(&action.detail) && next.card_set.enabled() {
            crate::card_events::dispatch_before_bake_bread(
                &next.card_set,
                player,
                &mut next.cards,
                &mut next.public.players,
                &mut next.public.card_accumulations,
                &mut next.public.improvement_market,
                &mut next.delayed_well,
                next.public.round,
                &next.public.used,
                &next.public.space_occupant_players,
                &mut next.event_budget,
                &mut next.public.card_uses,
                &next.card_use_limits,
                &mut next.pending,
                allow_pause,
            )?
        } else {
            Transition::Completed
        };
        let (card_transition, pause_step) = if matches!(&before_transition, Transition::Paused(_)) {
            (
                before_transition,
                Some(crate::pending::ChainStep::BeforeBakeBread),
            )
        } else {
            next.execute_work(player, &action)?;
            next.apply_post_work_card_effects(
                player,
                &action,
                &self.public.players[player],
                allow_pause,
                &self.public.accumulations,
                &self.public.animal_accumulations,
            )?
        };
        match card_transition {
            Transition::Completed => {}
            Transition::Paused(pending) if !allow_pause => {
                // R2-P0-2 / PR #392 headless contract: `apply` /
                // `apply_with_harvest_policy` cannot represent a paused state.
                // A decision with a deterministic, legal default (the A-deck
                // after_worker_space cards, whose handlers only offer legal
                // options) is instead committed and resolved with that default
                // inside this same transaction — so the AI, headless runners
                // and batch simulations never stall on it. The default travels
                // as a real `pending_resolution` event, so replay and the
                // re-run hash stay exact. Every other decision keeps the
                // precise Err below: `next` is NOT committed, so the game is
                // byte-for-byte unchanged.
                let Some(default) = pending.kind.default_resolution() else {
                    return Err(
                        "action paused on a pending decision; apply cannot represent an \
                         interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                            .into(),
                    );
                };
                self.commit_pause_decision(
                    next,
                    pending,
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    pause_step,
                    before,
                    record,
                )?;
                // Resolve the default and run its continuation. The resumed
                // chain may pause again on another default-resolvable decision
                // (two A-deck cards in play at once); keep resolving those so
                // the one-shot contract still completes, but refuse a decision
                // that genuinely needs a player rather than guessing.
                let mut transition =
                    self.resolve_pending_and_resume_with_harvest_policy(default, policy)?;
                for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                    let Transition::Paused(ref second) = transition else {
                        return Ok(transition);
                    };
                    let Some(next_default) = second.kind.default_resolution() else {
                        return Err(
                            "action paused on a pending decision; apply cannot represent an \
                             interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                                .into(),
                        );
                    };
                    transition =
                        self.resolve_pending_and_resume_with_harvest_policy(next_default, policy)?;
                }
                return Err("headless default resolution did not converge".into());
            }
            Transition::Paused(pending) => {
                let transition = self.commit_pause_decision(
                    next,
                    pending,
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    pause_step,
                    before,
                    record,
                )?;
                return Ok(transition);
            }
        }
        // A025 Bassinet: consume the once-per-round ability when this
        // placement enters the round's first non-accumulating space through
        // the shared-entry exception, then run the shared space/worker
        // bookkeeping (chronological-first record, occupants, used set).
        next.consume_bassinet_share(player, action.space);
        next.commit_worker_placement(player, action.space);
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        if !will_harvest && (forced.is_some() || forced_breeding.is_some()) {
            return Err("harvest plans supplied on non-harvest move".into());
        }
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = forced {
                value
            } else {
                let mut preview = next.clone();
                if preview.card_set.enabled() {
                    preview.dispatch_work_phase_end()?;
                }
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            if preview.card_set.enabled() {
                preview.dispatch_work_phase_end()?;
            }
            preview.harvest_through_feeding(harvest_plans.as_deref().expect("feeding plans"))?;
            let plans = if let Some(value) = forced_breeding {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (player, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut player.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::validation::check_incremental_or_full(&next, self)?;
        if record {
            let after = next.state_hash();
            next.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload: serde_json::to_value(RecordedAction::Work {
                    player,
                    action,
                    harvest_plans,
                    breeding_plans,
                })
                .map_err(|e| e.to_string())?,
                before,
                after,
            });
        }
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        if !allow_pause && matches!(transition, Transition::Paused(_)) {
            let original = self.clone();
            *self = next;
            let mut current = transition;
            for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                let Transition::Paused(ref pending) = current else {
                    return Ok(current);
                };
                let Some(default) = pending.kind.default_resolution() else {
                    *self = original;
                    return Err("round-start decision requires a player choice".into());
                };
                current = match self.resolve_pending_and_resume(default) {
                    Ok(value) => value,
                    Err(error) => {
                        *self = original;
                        return Err(error);
                    }
                };
            }
            *self = original;
            return Err("round-start decisions did not converge".into());
        }
        *self = next;
        Ok(transition)
    }

    /// Commit the mid-action state of a paused card-effect decision and stamp
    /// the engine-level metadata (Issue #268): the decision id, the
    /// pre-decision `state_hash_before`, the typed post-work continuation, and
    /// the paused `work` event (whose `after` is the paused hash). Shared by
    /// the pause path (`apply_with_plans`, full interrupt contract) and the
    /// PR #392 headless path (one-shot `apply`, which then resolves a
    /// deterministic default) so the two cannot drift apart.
    #[allow(clippy::too_many_arguments)]
    fn commit_pause_decision(
        &mut self,
        next: Game,
        mut pending: Box<crate::pending::PendingDecision>,
        player: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
        pause_step: Option<crate::pending::ChainStep>,
        before: String,
        record: bool,
    ) -> Result<Transition> {
        // P1-3 FIX (origin/main): capture the pre-action player BEFORE the
        // commit, so the ClayConstruction trigger on resume sees the player
        // without the improvement this action bought.
        let previous_player = self.public.players[player].clone();
        let placement = crate::pending::PlacementSnapshot {
            ordinal: self.public.workers_placed[player] + 1,
            accumulations: self.public.accumulations.clone(),
            animal_accumulations: self.public.animal_accumulations.clone(),
        };
        // P0-1: commit the mid-action state (worker action + partial card
        // effects applied) so resume does not lose mid-action modifications.
        *self = next;
        let decision_id = self.next_decision_id;
        self.next_decision_id += 1;
        pending.id = decision_id;
        pending.state_hash_before = self.state_hash();
        // Build continuation from the pause context (card index, effect index)
        // and the work completion data needed to finish the action.
        let after = pending
            .context
            .get("card_index")
            .and_then(|v| v.as_u64())
            .and_then(|ci| {
                pending
                    .context
                    .get("effect_index")
                    .and_then(|v| v.as_u64())
                    .map(|ei| crate::pending::ChainPosition {
                        card_index: ci as usize,
                        effect_index: ei as usize,
                    })
            })
            .unwrap_or(crate::pending::ChainPosition {
                card_index: 0,
                effect_index: 0,
            });
        // P1-3: pass the actual ChainStep from apply_post_work_card_effects
        // through the pause path.
        let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
        // The phase the pause occurred in: a #270 ChooseTriggerOrder pause
        // records the phase it collected the simultaneous triggers in ("After")
        // in its context; the classic #268 Interrupt pause has none, so it
        // defaults to Interrupt.
        let pause_phase = pending
            .context
            .get("phase")
            .and_then(|v| v.as_str())
            .map(|s| match s {
                "After" => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            })
            .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
        let resume = crate::pending::PostWorkResume {
            step,
            phase: pause_phase,
            after,
            // First segment of the logical action: the space/worker
            // bookkeeping has NOT been applied yet (it happens at
            // completion in `resume_post_work`).
            space_applied: false,
        };
        let completion = Box::new(crate::pending::WorkCompletion {
            action: action.clone(),
            previous_player,
            placement: Some(placement),
            harvest_plans: forced.clone(),
            breeding_plans: forced_breeding.clone(),
            logged_before: if record {
                before.clone()
            } else {
                String::new()
            },
        });
        pending.continuation = crate::pending::Continuation::PostWork {
            player,
            resume,
            completion,
        };
        // Commit the stamped decision to self so it survives.
        self.pending = Some((*pending).clone());
        // Record the work event NOW, with `after` = the paused state.
        // The mid-action state is committed (P0-1), so the event log must
        // be able to reproduce it; the resolution event (logged by
        // `resolve_pending_and_resume`) then chains to the final state.
        if record {
            let payload = serde_json::to_value(RecordedAction::Work {
                player,
                action: action.clone(),
                harvest_plans: forced.clone(),
                breeding_plans: forced_breeding.clone(),
            })
            .map_err(|e| e.to_string())?;
            self.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload,
                before,
                after: self.state_hash(),
            });
        }
        Ok(Transition::Paused(pending))
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_before_work_pause_decision(
        &mut self,
        next: Game,
        mut pending: Box<crate::pending::PendingDecision>,
        player: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
        next_card_index: usize,
        before: String,
        record: bool,
    ) -> Result<Transition> {
        let previous_player = self.public.players[player].clone();
        let placement = crate::pending::PlacementSnapshot {
            ordinal: self.public.workers_placed[player] + 1,
            accumulations: self.public.accumulations.clone(),
            animal_accumulations: self.public.animal_accumulations.clone(),
        };
        *self = next;
        let decision_id = self.next_decision_id;
        self.next_decision_id += 1;
        pending.id = decision_id;
        pending.state_hash_before = self.state_hash();
        let completion = Box::new(crate::pending::WorkCompletion {
            action: action.clone(),
            previous_player,
            placement: Some(placement),
            harvest_plans: forced.clone(),
            breeding_plans: forced_breeding.clone(),
            logged_before: if record {
                before.clone()
            } else {
                String::new()
            },
        });
        pending.continuation = crate::pending::Continuation::BeforeWork {
            player,
            next_card_index,
            completion,
        };
        self.pending = Some((*pending).clone());
        if record {
            let payload = serde_json::to_value(RecordedAction::Work {
                player,
                action: action.clone(),
                harvest_plans: forced.clone(),
                breeding_plans: forced_breeding.clone(),
            })
            .map_err(|e| e.to_string())?;
            self.log.events.push(Event {
                player: Some(player),
                kind: "work".into(),
                payload,
                before,
                after: self.state_hash(),
            });
        }
        Ok(Transition::Paused(pending))
    }

    /// Resume a work action paused in the before-work card phase, executing
    /// any remaining before-work triggers, then the core work action, post-work
    /// card effects, and worker/round completion.
    pub(crate) fn resume_before_work(
        &mut self,
        player: usize,
        next_card_index: usize,
        completion: crate::pending::WorkCompletion,
    ) -> Result<Transition> {
        let mut next = self.clone();
        if next.card_set.enabled() {
            if let Some((mut decision, next_idx)) = crate::card_events::dispatch_before_work_step(
                &next.card_set,
                player,
                &completion.action,
                &next.public.players,
                &mut next.event_budget,
                &mut next.public.card_uses,
                &mut next.public.card_uses_game,
                &next.card_use_limits,
                next_card_index,
            )? {
                let decision_id = next.next_decision_id;
                next.next_decision_id += 1;
                decision.id = decision_id;
                decision.state_hash_before = next.state_hash();
                decision.continuation = crate::pending::Continuation::BeforeWork {
                    player,
                    next_card_index: next_idx,
                    completion: Box::new(completion),
                };
                next.pending = Some(decision.clone());
                *self = next;
                return Ok(Transition::Paused(Box::new(decision)));
            }
        }
        let pre_work_player = next.public.players[player].clone();
        let pre_work_accum = next.public.accumulations.clone();
        let pre_work_animal_accum = next.public.animal_accumulations.clone();
        next.execute_work(player, &completion.action)?;
        let (card_transition, pause_step) = next.apply_post_work_card_effects(
            player,
            &completion.action,
            &pre_work_player,
            true,
            &pre_work_accum,
            &pre_work_animal_accum,
        )?;
        if let Transition::Paused(mut pending) = card_transition {
            let decision_id = next.next_decision_id;
            next.next_decision_id += 1;
            pending.id = decision_id;
            pending.state_hash_before = next.state_hash();
            let after = pending
                .context
                .get("card_index")
                .and_then(|v| v.as_u64())
                .and_then(|ci| {
                    pending
                        .context
                        .get("effect_index")
                        .and_then(|v| v.as_u64())
                        .map(|ei| crate::pending::ChainPosition {
                            card_index: ci as usize,
                            effect_index: ei as usize,
                        })
                })
                .unwrap_or(crate::pending::ChainPosition {
                    card_index: 0,
                    effect_index: 0,
                });
            let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
            let pause_phase = pending
                .context
                .get("phase")
                .and_then(|v| v.as_str())
                .map(|s| match s {
                    "After" => crate::card_events::TriggerPhase::After,
                    _ => crate::card_events::TriggerPhase::Interrupt,
                })
                .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
            let mut updated_completion = completion;
            updated_completion.previous_player = pre_work_player;
            pending.continuation = crate::pending::Continuation::PostWork {
                player,
                resume: crate::pending::PostWorkResume {
                    step,
                    phase: pause_phase,
                    after,
                    space_applied: false,
                },
                completion: Box::new(updated_completion),
            };
            next.pending = Some((*pending).clone());
            *self = next;
            return Ok(Transition::Paused(pending));
        }
        next.consume_bassinet_share(player, completion.action.space);
        next.commit_worker_placement(player, completion.action.space);
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);
        let policy = crate::harvest::SimpleHarvestDetails;
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            preview.harvest_fields()?;
            preview.feed_after_fields(harvest_plans.as_deref().expect("feeding plans"))?;
            let plans = if let Some(value) = completion.breeding_plans {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (p, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut p.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        crate::validation::check_incremental_or_full(&next, self)?;
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        *self = next;
        Ok(transition)
    }

    /// Does the current placement finish a round that includes a harvest?
    /// The UI uses this to pause before the harvest choices are committed.
    pub fn will_harvest_after_work(&self) -> bool {
        if self.public.finished {
            return false;
        }
        let mut placed = self.public.workers_placed.clone();
        placed[self.public.active_player] += 1;
        placed == self.public.work_quota && HARVEST_ROUNDS.contains(&self.public.round)
    }

    /// Read-only harvest preview for an explicitly chosen final placement.
    /// The result contains public information only; the internal preview
    /// retains hidden data but is never sent to the browser.
    pub fn preview_harvest(
        &self,
        action: &Action,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState> {
        let id = self.public.active_player;
        if !self.will_harvest_after_work()
            || (!self.available_spaces().contains(&action.space)
                && !self.passive_shared_space_allowed(id, action.space))
        {
            return Err("not a legal last placement before harvest".into());
        }
        let mut next = self.clone();
        let id = next.public.active_player;
        next.execute_work(id, action)?;
        let (transition, _) = next.apply_post_work_card_effects(
            id,
            action,
            &self.public.players[id],
            false,
            &self.public.accumulations,
            &self.public.animal_accumulations,
        )?;
        // PR #392 headless contract inside the read-only preview: a decision
        // with a deterministic, legal default (the A-deck after_worker_space
        // cards) is resolved with that default on the discarded clone, so the
        // UI preview stays usable for games that play those cards. A decision
        // that genuinely needs a player choice keeps the precise error: the
        // preview never guesses a player's choice. The pending hash is stamped
        // here because the preview commits nothing — the same stamp
        // `commit_pause_decision` writes on the committed path.
        let mut transition = transition;
        while let Transition::Paused(ref pending) = transition {
            let Some(resolution) = pending.kind.default_resolution() else {
                return Err("preview cannot handle paused decision".into());
            };
            let hash = next.state_hash();
            if let Some(pending) = next.pending.as_mut() {
                pending.state_hash_before = hash;
            }
            transition = next.resolve_pending_and_resume(resolution)?;
        }
        // A025 Bassinet: same shared logic as in apply_with_plans_impl.
        next.consume_bassinet_share(id, action.space);
        next.commit_worker_placement(id, action.space);
        if next.card_set.enabled() {
            next.dispatch_work_phase_end()?;
        }
        if let Some(plans) = feeding {
            next.harvest_through_feeding(plans)?;
        } else {
            next.harvest_fields()?;
        }
        Ok(next.public)
    }

    /// Read-only legality probe for free actions. Reuse the *same* transactional
    /// path as `apply_free`, including its invariant checks, so the probe
    /// cannot disagree with the committed rule engine. No events or state are
    /// added to `self` (only to the discarded clone).
    pub fn validate_free(&self, player: usize, free: &FreeAction) -> Result<()> {
        let mut probe = self.search_clone();
        probe.apply_free(player, free.clone())
    }

    pub fn apply_free(&mut self, player: usize, free: FreeAction) -> Result<()> {
        if self.public.finished || player >= self.public.players.len() {
            return Err("not an active game/player".into());
        }
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        let mut next = self.clone();
        let record = self.record_events;
        let before = if record {
            self.state_hash()
        } else {
            String::new()
        };
        // Same per-action budget reset as apply_with_plans.
        next.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        next.execute_free(player, &free)?;
        crate::validation::check_free_action_or_full(&next, self, player)?;
        if record {
            let after = next.state_hash();
            next.log.events.push(Event {
                player: Some(player),
                kind: "free".into(),
                payload: serde_json::to_value(RecordedAction::Free {
                    player,
                    action: free,
                })
                .map_err(|e| e.to_string())?,
                before,
                after,
            });
        }
        *self = next;
        Ok(())
    }
    pub fn replay(config: Config, events: &[Event]) -> Result<Self> {
        Self::replay_with_cards(config, crate::cards::CardSet::default(), events)
    }
    pub fn replay_with_cards(
        config: Config,
        cards: crate::cards::CardSet,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup(config, cards, None, events)
    }
    /// Replay with explicitly drafted hands, or with a seed-based random deal.
    /// Existing callers preserve the historical game-seed start-player draw.
    pub fn replay_with_setup(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup_and_start_player(config, cards, hands, None, events)
    }

    /// Replay a draft whose first start player was publicly drawn before picking.
    pub fn replay_with_setup_and_start_player(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        first_start_player: Option<usize>,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup_and_start_player_inner(
            config,
            cards,
            hands,
            first_start_player,
            events,
            false,
        )
    }
    /// Internal replay with optional pause-at-end handling for load_json verification.
    pub(crate) fn replay_with_setup_and_start_player_inner(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        first_start_player: Option<usize>,
        events: &[Event],
        expect_pause_at_end: bool,
    ) -> Result<Self> {
        let mut g = match (hands, first_start_player) {
            (Some(hands), Some(starter)) => {
                Game::with_cards_and_hands_with_start_player(config, cards, hands, starter)?
            }
            (Some(hands), None) => Game::with_cards_and_hands(config, cards, hands)?,
            (None, None) => Game::with_cards(config, cards)?,
            (None, Some(_)) => return Err("start player override requires draft hands".into()),
        };
        // Replay events with pause/resume handling. A work event that paused
        // in the original game is followed by a pending_resolution event.
        // We detect this by looking ahead one event.
        let mut event_iter = events.iter().peekable();
        while let Some(event) = event_iter.next() {
            let action: RecordedAction =
                serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
            let is_work = matches!(action, RecordedAction::Work { .. });
            if is_work {
                // Check if next event is pending_resolution (indicating a pause occurred)
                let next_is_resolution = event_iter
                    .peek()
                    .map(|e| e.kind == "pending_resolution")
                    .unwrap_or(false);
                // Also check if this is the last event and we expect a pause at the end
                let is_last_event = event_iter.peek().is_none();
                if next_is_resolution || (expect_pause_at_end && is_last_event) {
                    // Original game paused: use apply_with_plans and process resolution next
                    g.apply_recorded_with_pause(event)?;
                    // The next event (pending_resolution) will be processed in the next iteration
                } else {
                    // Original game did not pause: use one-shot apply_with_harvest_policy
                    g.apply_recorded_no_pause(event)?;
                }
            } else {
                // Free actions and pending_resolution events use the standard path
                g.apply_recorded(event)?;
            }
        }
        Ok(g)
    }
    /// Apply one committed event, checking the before/after state hashes.
    /// [`Self::replay_with_setup`] and the M12 episode-data conversion share
    /// this single validation path so they cannot drift apart.
    pub fn apply_recorded(&mut self, event: &Event) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                // Determine if this is a harvest turn by checking the state
                // before the action (current replay state).
                let is_harvest_turn = self.will_harvest_after_work();
                if is_harvest_turn {
                    // Harvest turn: the original game used apply_with_harvest_policy
                    // with the recorded feeding/breeding plans.
                    struct ReplayHarvestPolicy {
                        feeding: Vec<FeedingPlan>,
                        breeding: Vec<BreedingPlan>,
                    }
                    impl HarvestDetailPolicy for ReplayHarvestPolicy {
                        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                            self.feeding[obs.player_id].clone()
                        }
                        fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
                            self.breeding[obs.player_id].clone()
                        }
                    }
                    let feeding = harvest_plans
                        .unwrap_or_else(|| vec![FeedingPlan::default(); self.config.players]);
                    let breeding = breeding_plans.unwrap_or_else(|| {
                        (0..self.config.players)
                            .map(|i| BreedingPlan::simple(&self.public.players[i]))
                            .collect()
                    });
                    let policy = ReplayHarvestPolicy { feeding, breeding };
                    self.apply_with_harvest_policy(action, &policy)?;
                } else {
                    // Non-harvest turn: the original game used apply (one-shot).
                    // Use apply_with_harvest_policy with SimpleHarvestDetails to match.
                    self.apply_with_harvest_policy(action, &SimpleHarvestDetails)?;
                }
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution {
                player,
                decision_id,
                resolution,
                harvest_plans,
                breeding_plans,
                ..
            } => {
                if event.kind != "pending_resolution" || event.player != Some(player) {
                    return Err("replay pending_resolution metadata/player mismatch".into());
                }
                // Verify the decision ID matches (if we have a pending decision)
                if let Some(pending) = self.pending.as_ref() {
                    if pending.id != decision_id {
                        return Err("replay pending decision ID mismatch".into());
                    }
                    if let (
                        crate::pending::PendingKind::RoundSpace { round, entries },
                        crate::pending::PendingResolution::RoundSpace { entry, .. },
                    ) = (&pending.kind, &resolution)
                    {
                        let delivery = entries
                            .get(*entry)
                            .ok_or("invalid replay reservation index")?;
                        let expected = serde_json::json!({ "round": round, "delivery": delivery });
                        if event
                            .payload
                            .get("PendingResolution")
                            .and_then(|v| v.get("round_space"))
                            != Some(&expected)
                        {
                            return Err("replay reservation metadata mismatch".into());
                        }
                    }
                }
                // During replay, resolve the pending decision AND run its continuation
                // (if any) to match the original game's resume behavior, including any
                // harvest/breeding plans recorded when resuming into a harvest.
                match (harvest_plans, breeding_plans) {
                    (Some(feeding), Some(breeding)) => {
                        if feeding.len() != self.config.players
                            || breeding.len() != self.config.players
                        {
                            return Err("replay harvest plan count mismatch".into());
                        }
                        struct ReplayHarvestPolicy {
                            feeding: Vec<FeedingPlan>,
                            breeding: Vec<BreedingPlan>,
                        }
                        impl HarvestDetailPolicy for ReplayHarvestPolicy {
                            fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                                self.feeding[obs.player_id].clone()
                            }
                            fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
                                self.breeding[obs.player_id].clone()
                            }
                        }
                        let policy = ReplayHarvestPolicy { feeding, breeding };
                        self.resolve_pending_and_resume_with_harvest_policy(resolution, &policy)
                            .map(|_| ())?;
                    }
                    (None, None) => {
                        self.resolve_pending_and_resume(resolution).map(|_| ())?;
                    }
                    _ => {
                        return Err("replay harvest decisions missing or unexpected".into());
                    }
                }
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        Ok(())
    }

    /// Variant of `apply_recorded` for work events that DID pause in the
    /// original game. Uses `apply_with_plans` (allow_pause=true) to match
    /// the pausing behavior, and expects the next event to be a
    /// `pending_resolution` that will resolve the pause.
    fn apply_recorded_with_pause(&mut self, event: &Event) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                // Use apply_with_plans which allows pauses (allow_pause=true)
                let transition = self.apply_with_plans(
                    action,
                    harvest_plans.clone(),
                    breeding_plans.clone(),
                    &SimpleHarvestDetails,
                )?;
                // The work event's `after` hash should be the paused state (if paused)
                // or the final state (if completed). Since we detected a pending_resolution
                // next, we expect a pause.
                if transition == Transition::Completed
                    && (harvest_plans.is_some() || breeding_plans.is_some())
                {
                    return Err("replay harvest decisions missing or unexpected".into());
                }
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution { .. } => {
                return Err("pending_resolution not expected in with-pause path".into());
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        Ok(())
    }

    /// Variant of `apply_recorded` for work events that did NOT pause in the
    /// original game. Uses `apply_with_harvest_policy` (allow_pause=false) to
    /// match the one-shot apply behavior. Used for work events without a
    /// following pending_resolution, and for all free/pending_resolution events.
    fn apply_recorded_no_pause(&mut self, event: &Event) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                // Determine if this is a harvest turn by checking the state
                // before the action (current replay state).
                let is_harvest_turn = self.will_harvest_after_work();
                // The recorded plans must match the turn shape: a harvest turn
                // carries both feeding and breeding plans; a non-harvest turn
                // carries none. A missing/unexpected set is a tampered or
                // truncated log and must be rejected (replay_integrity).
                if is_harvest_turn {
                    if harvest_plans.is_none() || breeding_plans.is_none() {
                        return Err("replay harvest decisions missing or unexpected".into());
                    }
                } else if harvest_plans.is_some() || breeding_plans.is_some() {
                    return Err("replay harvest decisions missing or unexpected".into());
                }
                if is_harvest_turn {
                    // Harvest turn: the original game used apply_with_harvest_policy
                    // with the recorded feeding/breeding plans.
                    struct ReplayHarvestPolicy {
                        feeding: Vec<FeedingPlan>,
                        breeding: Vec<BreedingPlan>,
                    }
                    impl HarvestDetailPolicy for ReplayHarvestPolicy {
                        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                            self.feeding[obs.player_id].clone()
                        }
                        fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
                            self.breeding[obs.player_id].clone()
                        }
                    }
                    let feeding = harvest_plans
                        .unwrap_or_else(|| vec![FeedingPlan::default(); self.config.players]);
                    let breeding = breeding_plans.unwrap_or_else(|| {
                        (0..self.config.players)
                            .map(|i| BreedingPlan::simple(&self.public.players[i]))
                            .collect()
                    });
                    let policy = ReplayHarvestPolicy { feeding, breeding };
                    self.apply_with_harvest_policy(action, &policy)?;
                } else {
                    // Non-harvest turn: the original game used apply (one-shot).
                    // Use apply_with_harvest_policy with SimpleHarvestDetails to match.
                    self.apply_with_harvest_policy(action, &SimpleHarvestDetails)?;
                }
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution { .. } => {
                return Err("pending_resolution not expected in no-pause path".into());
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        Ok(())
    }
}
/// This is the single implementation shared by `next_worker_or_round`
/// and the validation layer (`check_incremental`/`check_free_action`).
/// Returns the index of the next player who has not placed all their workers,
/// or `n` (player count) if all players have placed their quota (round should advance).
pub fn expected_active_player(
    start_player: usize,
    workers_placed: &[u8],
    work_quota: &[u8],
) -> usize {
    let n = workers_placed.len();
    let mut next = start_player;
    for _ in 0..n {
        next = (next + 1) % n;
        if workers_placed[next] < work_quota[next] {
            return next;
        }
    }
    n // all players have placed their quota
}

impl Game {
    /// Resolve one already-removed reservation. The caller snapshots the game,
    /// so a rejected choice rolls back the removal and any resource changes.
    pub(crate) fn execute_round_space_delivery(
        &mut self,
        player: usize,
        delivery: crate::model::RoundSpaceDelivery,
        detail: Option<&Detail>,
    ) -> Result<()> {
        use crate::model::{RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};
        let action = delivery.action.ok_or("reservation has no action")?;
        if let RoundSpaceAction::BuildRoom {
            required_house: Some(house),
        } = &action
        {
            if self.public.players[player].house != *house {
                return if detail.is_none() {
                    Ok(())
                } else {
                    Err("reservation condition not met".into())
                };
            }
        }
        match delivery.payload {
            RoundSpacePayload::Good { good, amount } => {
                let supply = &mut self.public.players[player].supply;
                let total = supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                supply.set(good, total);
            }
            RoundSpacePayload::Animal { animal, amount } => {
                let plan = crate::card_events::auto_animal_plan(
                    &self.public.players[player],
                    animal,
                    amount,
                );
                place_animals(
                    &mut self.public.players[player],
                    &plan,
                    amount,
                    &self.card_set.definitions,
                )?;
            }
            _ => {}
        }
        let Some(detail) = detail else { return Ok(()) };
        match (&action, detail) {
            (RoundSpaceAction::BuildStable, Detail::Build { rooms, stables })
                if rooms.is_empty() && stables.len() == 1 =>
            {
                build_stable_with_wood(&mut self.public.players[player], stables[0], 0)
            }
            (RoundSpaceAction::BuildRoom { .. }, Detail::Build { rooms, stables })
                if rooms.len() == 1 && stables.is_empty() =>
            {
                let p = &mut self.public.players[player];
                let i = rooms[0];
                if i >= FARM_CELLS
                    || !matches!(p.farm[i].tile, Tile::Empty)
                    || p.farm[i].stable
                    || !neighbors(i)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Room))
                {
                    return Err("room location illegal".into());
                }
                p.farm[i].tile = Tile::Room;
                Ok(())
            }
            (RoundSpaceAction::Plow { food_cost }, Detail::Plow { cell }) => {
                let p = &mut self.public.players[player];
                p.supply.pay(Good::Food, *food_cost)?;
                plow(p, *cell)
            }
            (RoundSpaceAction::ChooseAction { options }, detail) => {
                let (required, space) = match detail {
                    Detail::Sow { bake: 0, .. } => {
                        (RoundSpaceGrantedAction::Sow, Space::GrainUtilization)
                    }
                    Detail::SowDetailed { baking, .. } if baking.is_empty() => {
                        (RoundSpaceGrantedAction::Sow, Space::GrainUtilization)
                    }
                    Detail::Fence { .. } | Detail::FenceDetailed { .. } => {
                        (RoundSpaceGrantedAction::Fence, Space::Fencing)
                    }
                    Detail::PlayMinor { .. }
                    | Detail::PlayMinorChoice { .. }
                    | Detail::PlayMinorWithRoundSpaces { .. } => (
                        RoundSpaceGrantedAction::MinorImprovement,
                        Space::MajorImprovement,
                    ),
                    Detail::PlayOccupationWithRoundSpaces { card_id, rounds }
                        if options.contains(&RoundSpaceGrantedAction::FreeOccupation) =>
                    {
                        let temporary = selected_round_space_card_set(
                            &self.card_set,
                            card_id,
                            self.public.round,
                            rounds,
                        )?;
                        let original =
                            std::mem::replace(&mut self.card_set, std::sync::Arc::new(temporary));
                        let nested = crate::model::RoundSpaceDelivery {
                            card_id: delivery.card_id.clone(),
                            payload: RoundSpacePayload::Marker,
                            action: Some(action.clone()),
                        };
                        let result = self.execute_round_space_delivery(
                            player,
                            nested,
                            Some(&Detail::PlayOccupation {
                                card_id: card_id.clone(),
                            }),
                        );
                        self.card_set = original;
                        return result;
                    }
                    Detail::PlayOccupation { card_id }
                        if options.contains(&RoundSpaceGrantedAction::FreeOccupation) =>
                    {
                        crate::cards::play_validate_pay(
                            &self.card_set,
                            &mut self.cards.hands[player],
                            &mut self.public.players[player],
                            card_id,
                            crate::cards::CardKind::Occupation,
                            self.public.round,
                            0,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand(&mut ctx, player, card_id)?;
                        dispatch_play_with_accumulations(
                            &self.card_set,
                            player,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false,
                        )?;
                        return Ok(());
                    }
                    _ => return Err("detail does not match a granted action".into()),
                };
                if !options.contains(&required) {
                    return Err("action not granted by reservation".into());
                }
                if required == RoundSpaceGrantedAction::Sow {
                    self.dispatch_granted_sow_effects(player, detail, true)?;
                }
                self.execute_work(
                    player,
                    &Action {
                        space,
                        detail: detail.clone(),
                    },
                )?;
                if required == RoundSpaceGrantedAction::Sow {
                    self.dispatch_granted_sow_effects(player, detail, false)?;
                }
                Ok(())
            }
            _ => Err("detail does not match reservation".into()),
        }
    }

    fn dispatch_granted_sow_effects(
        &mut self,
        player: usize,
        detail: &Detail,
        before: bool,
    ) -> Result<()> {
        // Legacy effects share WorkerPlaced dispatch. Filter to the applicable
        // sow timing so no worker-space effect fires for a worker-free action.
        let mut sow_cards = (*self.card_set).clone();
        for card in &mut sow_cards.definitions {
            card.effects.retain(|effect| {
                if before {
                    matches!(effect, crate::cards::CardEffect::AfterSowGain { .. })
                } else {
                    matches!(
                        effect,
                        crate::cards::CardEffect::AfterSowGainPerDistinctCrop { .. }
                    )
                }
            });
        }
        crate::card_events::dispatch_after_worker_with_accumulations(
            &sow_cards,
            player,
            Space::GrainUtilization,
            Some(detail.clone()),
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            self.public.start_player,
            &self.public.used,
            &mut self.public.accumulations,
            &self.public.animal_accumulations,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
            false,
            &mut self.public.well_food_schedule,
        )?;
        Ok(())
    }

    pub(crate) fn next_worker_or_round(
        &mut self,
        feeding: Option<&[FeedingPlan]>,
        breeding: Option<&[BreedingPlan]>,
    ) -> Result<()> {
        let n = self.public.players.len();
        let next = expected_active_player(
            self.public.active_player,
            &self.public.workers_placed,
            &self.public.work_quota,
        );
        if next < n {
            self.public.active_player = next;
            return Ok(());
        }
        // B117 情報屋 / B160 飲み屋の亭主: the work phase ends here — every
        // player placed their quota — and the printed trigger resolves
        // BEFORE the harvest starts. `public.used` still holds this round's
        // occupied spaces for B160's all-spaces-occupied condition.
        if self.card_set.enabled() {
            self.dispatch_work_phase_end()?;
        }
        if HARVEST_ROUNDS.contains(&self.public.round) {
            self.harvest(
                feeding.ok_or("missing feeding decisions")?,
                breeding.ok_or("missing breeding decisions")?,
            )?;
        }
        // C084 ライ麦飼料 family (A084/C084/D167): the round has fully
        // resolved (workers placed, harvest done). The dispatch fires in
        // every round; each card's own condition (non-harvest rounds only)
        // gates whether anything happens.
        if self.card_set.enabled() {
            self.dispatch_round_end()?;
        }
        if self.public.round == 14 {
            self.public.finished = true
        } else {
            self.start_round()?;
        }
        Ok(())
    }
    pub(crate) fn execute_work(&mut self, id: usize, act: &Action) -> Result<()> {
        // Optional post-renovation and B128 renovation windows last only until
        // the next worker action begins. A free action can consume them in the
        // interval after the triggering action; otherwise this is the decline.
        for player in &mut self.public.players {
            player.granted_actions.retain(|grant| {
                grant.kind != "after_renovation_exchange" && grant.kind != "renovation"
            });
        }
        let space = act.space;
        let detail = &act.detail;
        if let Detail::PlayMinorRoundSpaceOrder {
            card_id,
            first_payload,
        } = detail
        {
            if !matches!(space, Space::MeetingPlace | Space::MajorImprovement) {
                return Err("round-space order choice is not valid at this action".into());
            }
            let temporary =
                selected_round_space_order_card_set(&self.card_set, card_id, *first_payload)?;
            let original = std::mem::replace(&mut self.card_set, std::sync::Arc::new(temporary));
            let result = self.execute_work(
                id,
                &Action {
                    space,
                    detail: Detail::PlayMinor {
                        card_id: card_id.clone(),
                    },
                },
            );
            self.card_set = original;
            return result;
        }
        if let Detail::PlayMinorWithRoundSpaces { card_id, rounds }
        | Detail::PlayOccupationWithRoundSpaces { card_id, rounds } = detail
        {
            let ordinary = match detail {
                Detail::PlayMinorWithRoundSpaces { .. }
                    if matches!(space, Space::MeetingPlace | Space::MajorImprovement) =>
                {
                    Detail::PlayMinor {
                        card_id: card_id.clone(),
                    }
                }
                Detail::PlayOccupationWithRoundSpaces { .. }
                    if matches!(space, Space::Lessons | Space::ExtraLessons) =>
                {
                    Detail::PlayOccupation {
                        card_id: card_id.clone(),
                    }
                }
                _ => return Err("round-space card selection is not valid at this action".into()),
            };
            let temporary =
                selected_round_space_card_set(&self.card_set, card_id, self.public.round, rounds)?;
            let original = std::mem::replace(&mut self.card_set, std::sync::Arc::new(temporary));
            let result = self.execute_work(
                id,
                &Action {
                    space,
                    detail: ordinary,
                },
            );
            self.card_set = original;
            return result;
        }
        // D050 対外援助 (Foreign Aid): through the end of the game the
        // owner cannot use ANY action space in rounds 12-14. The gate
        // runs before the space match so every space (including
        // A025/A026 shared re-entries) is covered. Playing D050 itself in
        // round 12 is not blocked: the passive only exists after this
        // play resolves.
        if (12..=14).contains(&self.public.round)
            && self.player_has_passive(id, crate::cards::PassiveRule::BlockedRounds12to14)
        {
            return Err("D050 blocks action space use in rounds 12-14".into());
        }
        // B033 暖炉 (Mantlepiece): the owner can no longer renovate —
        // covers both redevelopment spaces (each performs the house
        // renovation in this engine).
        if matches!(space, Space::HouseRedevelopment | Space::FarmRedevelopment)
            && self.player_has_passive(id, crate::cards::PassiveRule::NoRenovation)
        {
            return Err("B033 blocks renovation".into());
        }
        // C032 張出便所 (Abort Oriel): the card cannot be played while ANY
        // player (including the owner) has 5+ cards in front. A single
        // gate at the action entry covers every play path through
        // execute_work (MeetingPlace/MajorImprovement PlayMinor,
        // PlayMinorChoice, GrowWithMinor).
        if self.card_set.enabled() {
            if let Some(card_id) = detail_played_card_id(detail) {
                if card_id == "C032"
                    && self
                        .public
                        .players
                        .iter()
                        .any(|q| q.played_cards.len() >= 5)
                {
                    return Err(
                        "C032 cannot be played while any player has 5+ cards in front".into(),
                    );
                }
            }
        }
        let mut field_gained_event: Option<(u32, bool)> = None; // (配置枚数, 耕耘か)
        let p = &mut self.public.players[id];
        match space {
            Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::WesternQuarry
            | Space::EasternQuarry
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::TravelingPlayers => {
                require_none(detail)?;
                let n = self.public.accumulations.remove(&space).unwrap_or(0);
                let (kind, _) = space
                    .accumulation_for(self.config.players)
                    .ok_or("not an accumulation space")?;
                p.supply.gain(kind, n);
            }
            Space::MeetingPlace => {
                // Handle card play first (before borrowing p for the rest).
                // PlayMinor is valid even when the card set is disabled: the
                // legacy main-branch semantics accept the detail and rely on
                // cards::play to reject plays when no set exists.
                match detail {
                    Detail::None => {}
                    Detail::PlayMinor { card_id } if self.card_set.enabled() => {
                        // Fail closed (same rule as the MajorImprovement arm).
                        if let Some(card) = self.card_set.definition(card_id) {
                            let choice_effects = card
                                .effects
                                .iter()
                                .filter(|e| {
                                    matches!(
                                        e,
                                        crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                            | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                                                ..
                                            }
                                    )
                                })
                                .count();
                            if choice_effects > 0 {
                                return Err(
                                    "card requires a choice: use PlayMinorChoice with the chosen option"
                                        .into(),
                                );
                            }
                        }
                        // Validate and pay costs
                        crate::cards::play_validate_pay(
                            &self.card_set,
                            &mut self.cards.hands[id],
                            &mut self.public.players[id],
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            self.public.round,
                            0,
                        )?;
                        // Canonical zone move: hand -> played (2016 Lookout p.6)
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand(&mut ctx, id, card_id)?;
                        // Dispatch Replace/Before phases for the new card only
                        // MeetingPlace + PlayMinor is a "Minor Improvement" action → improvement action path
                        dispatch_play_with_accumulations(
                            &self.card_set,
                            id,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            true, // is_improvement_action
                        )?;
                    }
                    Detail::PlayMinorChoice { card_id, option } if self.card_set.enabled() => {
                        // Same chain as the MajorImprovement arm: option
                        // index is action data (validated against the card's
                        // OnPlayChoiceGain option list), applied after the
                        // dispatcher's Before scan.
                        let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                        let choice_options: Vec<crate::cards::ChoiceGainOption> = card
                            .effects
                            .iter()
                            .find_map(|e| match e {
                                crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                                    Some(options.clone())
                                }
                                _ => None,
                            })
                            .unwrap_or_default();
                        if choice_options.is_empty() {
                            return Err("card does not offer an on-play choice".into());
                        }
                        if *option >= choice_options.len() {
                            return Err("on-play choice index out of range".into());
                        }
                        crate::cards::play_validate_pay(
                            &self.card_set,
                            &mut self.cards.hands[id],
                            &mut self.public.players[id],
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            self.public.round,
                            0,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand(&mut ctx, id, card_id)?;
                        dispatch_play_with_accumulations(
                            &self.card_set,
                            id,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            &self.public.used,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false,
                        )?;
                        // Points were applied centrally by dispatch_play; do not
                        // apply them a second time on this choice-play path.
                        {
                            let num_players = self.public.players.len();
                            let mut ctx = CardMoveCtx {
                                cards: &mut self.cards,
                                players: &mut self.public.players,
                                improvement_market: &mut self.public.improvement_market,
                            };
                            crate::card_zones::handle_post_play_destination(
                                &mut ctx,
                                &self.card_set,
                                id,
                                card_id,
                                num_players,
                            )
                            .map_err(|e| e.to_string())?;
                        }
                        crate::cards::apply_choice_gain(
                            &mut self.public.players[id],
                            &choice_options,
                            *option,
                        )?;
                    }
                    Detail::Buy {
                        improvement,
                        instant_bake,
                    } => {
                        // D026 / E024 passive: a played AllowMajorViaMinor card
                        // lets the owner build a major improvement with a Minor
                        // Improvement (MeetingPlace) action. Queried from played
                        // card definitions — no new Player state, and
                        // buy_improvement's normal cost/market/exchange rules
                        // are unchanged.
                        if !major_improvement_allowed_via_minor(
                            &self.card_set,
                            &p.played_cards,
                            *improvement,
                        ) && !crate::alt_action_access::major_access_rule_allows(
                            p,
                            *improvement,
                            crate::alt_action_access::ActionSourceKind::MinorImprovement,
                        ) {
                            return Err(format!(
                                "{improvement:?} is not allowed on MeetingPlace without a matching played passive"
                            ));
                        }
                        buy_improvement(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: *instant_bake,
                                allocation: None,
                                mode: PurchaseMode::Auto,
                            },
                        )?;
                        self.dispatch_after_major_improvement_placed(id)?;
                    }
                    _ => return Err("invalid starting-player details".into()),
                }
                // Now handle the rest of the action
                let n = self.public.accumulations.remove(&space).unwrap_or(0);
                self.public.players[id].supply.food += n;
                self.public.start_player = id;
            }
            Space::Lessons | Space::ExtraLessons => {
                // Occupation play: Lessons requires an occupation selection.
                // (2016 Lookout p.8: multiple card effects → active player's
                // chosen order; here the play IS the selection.)
                let Detail::PlayOccupation { card_id } = detail else {
                    return Err("occupation selection required".into());
                };
                let count = self.public.players[id]
                    .played_cards
                    .iter()
                    .filter(|pid| {
                        self.card_set
                            .definition(pid)
                            .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                    })
                    .count();
                let fee = if space == Space::Lessons {
                    u32::from(count > 0)
                } else if self.config.players == 3 || count >= 2 {
                    2
                } else {
                    1
                };
                crate::cards::play_validate_pay(
                    &self.card_set,
                    &mut self.cards.hands[id],
                    &mut self.public.players[id],
                    card_id,
                    crate::cards::CardKind::Occupation,
                    self.public.round,
                    fee,
                )?;
                // Canonical zone move: hand -> played (2016 Lookout p.6)
                let mut ctx = CardMoveCtx {
                    cards: &mut self.cards,
                    players: &mut self.public.players,
                    improvement_market: &mut self.public.improvement_market,
                };
                play_from_hand(&mut ctx, id, card_id)?;
                // Dispatch Replace/Before phases for the new card only
                // Lessons/ExtraLessons + PlayOccupation is an occupation action → NOT improvement action path
                dispatch_play_with_accumulations(
                    &self.card_set,
                    id,
                    card_id,
                    fee,
                    &mut self.cards,
                    &mut self.public.players,
                    &mut self.public.card_accumulations,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    self.public.round,
                    &self.public.used,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                    &mut self.pending,
                    false, // is_improvement_action
                )?;
            }
            Space::DayLaborer => {
                require_none(detail)?;
                p.supply.food += 2;
            }
            Space::GrainSeeds => {
                require_none(detail)?;
                p.supply.grain += 1;
            }
            Space::VegetableSeeds => {
                require_none(detail)?;
                p.supply.vegetable += 1;
            }
            Space::ResourceMarket => {
                match (self.config.players, detail) {
                    (2, Detail::None) => p.supply.stone += 1,
                    (3, Detail::MarketChoice(Good::Reed)) => p.supply.reed += 1,
                    (3, Detail::MarketChoice(Good::Stone)) => p.supply.stone += 1,
                    (4, Detail::None) => {
                        p.supply.reed += 1;
                        p.supply.stone += 1;
                    }
                    _ => return Err("incorrect resource market selection".into()),
                }
                p.supply.food += 1;
            }
            Space::Farmland => {
                if let Detail::Plow { cell } = detail {
                    pay_field_placement_cost(p, 1)?;
                    plow(p, *cell)?;
                    field_gained_event = Some((1, true));
                } else {
                    return Err("plow details required".into());
                }
            }
            Space::FarmExpansion => {
                if let Detail::Build { rooms, stables } = detail {
                    if rooms.is_empty() && stables.is_empty() {
                        return Err("build at least one item".into());
                    }
                    for &i in rooms {
                        build_room(p, i)?
                    }
                    for &i in stables {
                        build_stable(p, i)?
                    }
                } else {
                    return Err("build details required".into());
                }
            }
            Space::Fencing => match detail {
                Detail::Fence {
                    pastures,
                    clay_segments,
                } => build_pastures_with_clay(p, pastures, None, *clay_segments)?,
                Detail::FenceDetailed {
                    pastures,
                    occupancy,
                    clay_segments,
                } => build_pastures_with_clay(p, pastures, Some(occupancy), *clay_segments)?,
                _ => return Err("pasture details required".into()),
            },
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                // Round gate for ModestFamilyGrowth must be checked BEFORE any card play
                // (legacy semantics: gate error before paying costs)
                if space == Space::ModestFamilyGrowth && self.public.round < 5 {
                    return Err("modest family growth is only available from round 5".into());
                }
                // E155 空想家 (Visionary): through round 11 the owner cannot
                // grow family unless every OTHER player already has (family
                // past the starting 2). From round 12 the ban is over.
                if self.visionary_blocks_growth(id) {
                    return Err(
                        "E155 blocks family growth until round 11 unless every other player has grown"
                            .into(),
                    );
                }
                // Get player reference first for grow check
                let p = &mut self.public.players[id];
                // Family growth condition check BEFORE card play (2016 Lookout rules:
                // "family growth first, then minor improvement").
                // The card's own housing space (e.g., B010) must NOT count for this action's room check.
                grow(p, true)?;
                // Now handle card play if GrowWithMinor
                if let Detail::GrowWithMinor { card_id } = detail {
                    if !self.card_set.enabled() {
                        return Err("card set not enabled for GrowWithMinor".into());
                    }
                    // Validate and pay costs
                    crate::cards::play_validate_pay(
                        &self.card_set,
                        &mut self.cards.hands[id],
                        &mut self.public.players[id],
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        self.public.round,
                        0,
                    )?;
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand(&mut ctx, id, card_id)?;
                    // Dispatch Replace/Before phases
                    // FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor is a family growth action → NOT improvement action path
                    dispatch_play_with_accumulations(
                        &self.card_set,
                        id,
                        card_id,
                        0,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        &self.public.used,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        false, // is_improvement_action
                    )?;
                } else if !matches!(detail, Detail::None) {
                    return Err("invalid growth details".into());
                }
            }
            Space::FamilyGrowthNoRoom => {
                // E155 空想家: the growth ban covers the no-room growth too.
                if self.visionary_blocks_growth(id) {
                    return Err(
                        "E155 blocks family growth until round 11 unless every other player has grown"
                            .into(),
                    );
                }
                let p = &mut self.public.players[id];
                require_none(detail)?;
                grow(p, false)?;
            }
            Space::GrainUtilization => match detail {
                Detail::Sow { plantings, bake } => {
                    if plantings.is_empty() && *bake == 0 {
                        return Err("must sow or bake".into());
                    }
                    let sowed = !plantings.is_empty();
                    sow(p, plantings)?;
                    bake_bread(p, *bake)?;
                    // B054 肥料運搬車: the after-sow trigger fires once the
                    // sow resolved (official timing: after each Sow). An
                    // action that only baked never sowed and never fires it.
                    if sowed {
                        self.dispatch_after_sow(id)?;
                    }
                }
                Detail::SowDetailed { plantings, baking } => {
                    if plantings.is_empty() && baking.is_empty() {
                        return Err("must sow or bake".into());
                    }
                    let sowed = !plantings.is_empty();
                    sow(p, plantings)?;
                    bake_allocated(p, baking)?;
                    if sowed {
                        self.dispatch_after_sow(id)?;
                    }
                }
                _ => return Err("sow/bake details required".into()),
            },
            Space::Cultivation => {
                if let Detail::Cultivate {
                    plow: cell,
                    plantings,
                } = detail
                {
                    if cell.is_none() && plantings.is_empty() {
                        return Err("must cultivate".into());
                    }
                    if let Some(i) = cell {
                        pay_field_placement_cost(p, 1)?;
                        plow(p, *i)?;
                        field_gained_event = Some((1, true));
                    };
                    let sowed = !plantings.is_empty();
                    sow(p, plantings)?;
                    // Cultivation's plow half is not a sow; the trigger needs
                    // at least one planting.
                    if sowed {
                        self.dispatch_after_sow(id)?;
                    }
                } else {
                    return Err("cultivation details required".into());
                }
            }
            Space::MajorImprovement => match detail {
                // Handle card play first (before borrowing p for the rest)
                Detail::PlayMinor { card_id } if self.card_set.enabled() => {
                    // Fail closed: choice-requiring OnPlayChoiceGain cards
                    // (C007 刈り鋏) must be played through PlayMinorChoice so
                    // the chosen option is action data, never auto-resolved.
                    if let Some(card) = self.card_set.definition(card_id) {
                        let choice_effects = card
                            .effects
                            .iter()
                            .filter(|e| {
                                matches!(
                                    e,
                                    crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                        | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                                            ..
                                        }
                                )
                            })
                            .count();
                        if choice_effects > 0 {
                            return Err(
                                "card requires a choice: use PlayMinorChoice with the chosen option"
                                    .into(),
                            );
                        }
                    }
                    // Validate and pay costs (use internal fn; cards::play does full legacy for direct callers)
                    crate::cards::play_validate_pay(
                        &self.card_set,
                        &mut self.cards.hands[id],
                        &mut self.public.players[id],
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        self.public.round,
                        0,
                    )?;
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand(&mut ctx, id, card_id)?;
                    // Dispatch Replace/Before phases
                    // MajorImprovement + PlayMinor is a "Minor Improvement" action (on Major Improvement space) → improvement action path
                    dispatch_play_with_accumulations(
                        &self.card_set,
                        id,
                        card_id,
                        0,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        &self.public.used,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        true, // is_improvement_action
                    )?;
                }
                Detail::PlayMinorChoice { card_id, option } if self.card_set.enabled() => {
                    // Choice-requiring cards (C007 刈り鋏): validate the option
                    // index against the card's OnPlayChoiceGain options first,
                    // then run the same play chain; the chosen option is
                    // applied after the dispatcher's Before scan (which is a
                    // no-op for OnPlayChoiceGain).
                    let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                    let choice_options: Vec<crate::cards::ChoiceGainOption> = card
                        .effects
                        .iter()
                        .find_map(|e| match e {
                            crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                                Some(options.clone())
                            }
                            _ => None,
                        })
                        .unwrap_or_default();
                    if choice_options.is_empty() {
                        return Err("card does not offer an on-play choice".into());
                    }
                    if *option >= choice_options.len() {
                        return Err("on-play choice index out of range".into());
                    }
                    // Validate and pay costs
                    crate::cards::play_validate_pay(
                        &self.card_set,
                        &mut self.cards.hands[id],
                        &mut self.public.players[id],
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        self.public.round,
                        0,
                    )?;
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand(&mut ctx, id, card_id)?;
                    // Dispatch Replace/Before phases
                    dispatch_play_with_accumulations(
                        &self.card_set,
                        id,
                        card_id,
                        0,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        &self.public.used,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        false,
                    )?;
                    // Apply the chosen on-play gain option (C007).
                    crate::cards::apply_choice_gain(
                        &mut self.public.players[id],
                        &choice_options,
                        *option,
                    )?;
                }
                Detail::Buy {
                    improvement,
                    instant_bake,
                } => {
                    let p = &mut self.public.players[id];
                    buy_improvement(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: *instant_bake,
                            allocation: None,
                            mode: PurchaseMode::Auto,
                        },
                    )?;
                    self.dispatch_after_major_improvement_placed(id)?;
                }
                Detail::BuyDetailed {
                    improvement,
                    instant_baking,
                } => {
                    let p = &mut self.public.players[id];
                    buy_improvement(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: 0,
                            allocation: Some(instant_baking),
                            mode: PurchaseMode::Auto,
                        },
                    )?;
                    self.dispatch_after_major_improvement_placed(id)?;
                }
                Detail::BuyWithMode {
                    improvement,
                    instant_baking,
                    mode,
                } => {
                    let p = &mut self.public.players[id];
                    buy_improvement(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: 0,
                            allocation: Some(instant_baking),
                            mode: *mode,
                        },
                    )?;
                    self.dispatch_after_major_improvement_placed(id)?;
                }
                _ => return Err("improvement required".into()),
            },
            Space::HouseRedevelopment => match detail {
                Detail::Renovate {
                    bonus_improvement,
                    instant_bake,
                    pastures,
                } => {
                    if !pastures.is_empty() {
                        return Err("no fences on house redevelopment".into());
                    }
                    renovate(p)?;
                    if let Some(i) = bonus_improvement {
                        buy_improvement(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *i,
                            PurchaseArgs {
                                instant_bake: *instant_bake,
                                allocation: None,
                                mode: PurchaseMode::Auto,
                            },
                        )?;
                        self.dispatch_after_major_improvement_placed(id)?;
                    } else if *instant_bake > 0 {
                        return Err("instant bake without oven".into());
                    }
                }
                Detail::RenovateDetailed {
                    bonus_improvement,
                    instant_baking,
                    purchase_mode,
                    pastures,
                    occupancy,
                } => {
                    if !pastures.is_empty() || occupancy.is_some() {
                        return Err("fencing is not allowed on house redevelopment".into());
                    }
                    renovate(p)?;
                    if let Some(improvement) = bonus_improvement {
                        buy_improvement(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: 0,
                                allocation: Some(instant_baking),
                                mode: *purchase_mode,
                            },
                        )?;
                        self.dispatch_after_major_improvement_placed(id)?;
                    } else if !instant_baking.is_empty() || *purchase_mode != PurchaseMode::Auto {
                        return Err(
                            "improvement detail supplied without a bonus improvement".into()
                        );
                    }
                }
                _ => return Err("renovation details required".into()),
            },
            Space::FarmRedevelopment => match detail {
                Detail::Renovate {
                    bonus_improvement,
                    instant_bake,
                    pastures,
                } => {
                    if bonus_improvement.is_some() || *instant_bake > 0 {
                        return Err("no improvement on farm redevelopment".into());
                    }
                    renovate(p)?;
                    if !pastures.is_empty() {
                        build_pastures_with_clay(p, pastures, None, 0)?;
                    }
                }
                Detail::RenovateDetailed {
                    bonus_improvement,
                    instant_baking,
                    purchase_mode,
                    pastures,
                    occupancy,
                } => {
                    if bonus_improvement.is_some()
                        || !instant_baking.is_empty()
                        || *purchase_mode != PurchaseMode::Auto
                        || (pastures.is_empty() && occupancy.is_some())
                    {
                        return Err("only fencing follows farm redevelopment".into());
                    }
                    renovate(p)?;
                    if !pastures.is_empty() {
                        build_pastures_with_clay(p, pastures, occupancy.as_deref(), 0)?;
                    }
                }
                _ => return Err("renovation details required".into()),
            },
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket | Space::AnimalMarket => {
                if let Detail::Animals(plan) = detail {
                    let species = match space {
                        Space::SheepMarket => Some(Animal::Sheep),
                        Space::PigMarket => Some(Animal::Boar),
                        Space::CattleMarket => Some(Animal::Cattle),
                        _ => None,
                    };
                    if let Some(kind) = species {
                        if plan.animal != kind {
                            return Err("wrong species".into());
                        }
                    }
                    let quantity = if space == Space::AnimalMarket {
                        if plan.animal == Animal::Cattle {
                            p.supply.pay(Good::Food, 1)?;
                        } else if plan.animal == Animal::Sheep {
                            p.supply.food += 1;
                        }
                        1
                    } else {
                        self.public.animal_accumulations.remove(&space).unwrap_or(0)
                    };
                    place_animals(p, plan, quantity, &self.card_set.definitions)?;
                    // A153/B154: market/accumulation acquisition completed —
                    // the spec trigger `after_animal_acquisition` evaluates
                    // after every acquisition route.
                    crate::card_events::award_animal_acquisition_bonuses(&self.card_set, p)?;
                } else {
                    return Err("animal placement required".into());
                }
            }
        }
        // 耕耘で新規に畑を獲得した場合、after_field_gained / after_field_plowed を発火。
        if let Some((fields_gained, is_plow)) = field_gained_event {
            self.dispatch_field_gained(id, fields_gained, is_plow)?;
        }
        // End of a worker action: a space that shrank during the action (a
        // field sown on under A011, grain spent under C086, a pasture removed
        // under B011/C012) has already returned its surplus animals to the
        // general supply.
        crate::card_animal_hold::enforce_capacity(
            &mut self.public.players[id],
            &self.card_set.definitions,
        );
        Ok(())
    }
    fn execute_free(&mut self, id: usize, act: &FreeAction) -> Result<()> {
        let workers_placed = self.public.workers_placed[id];
        let p = &mut self.public.players[id];
        match act {
            FreeAction::ConvertCrop { good, quantity } => {
                if !matches!(good, Good::Grain | Good::Vegetable) || *quantity == 0 {
                    return Err("invalid crop conversion".into());
                }
                let food_per_good =
                    match good {
                        Good::Grain => 1,
                        Good::Vegetable => {
                            if p.improvements
                                .iter()
                                .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
                            {
                                3
                            } else if p.improvements.iter().any(|i| {
                                matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3)
                            }) {
                                2
                            } else {
                                1
                            }
                        }
                        _ => return Err("only raw grain/vegetables can be converted".into()),
                    };
                p.supply.pay(*good, *quantity)?;
                p.supply.gain(
                    Good::Food,
                    quantity.checked_mul(food_per_good).ok_or("food overflow")?,
                );
            }
            FreeAction::DiscardGood { good, quantity } => {
                if *quantity == 0 {
                    return Err("discard zero".into());
                }
                p.supply.pay(*good, *quantity)?;
            }
            FreeAction::PlaceWoodOnCard { card_id, quantity } => {
                if *quantity == 0 {
                    return Err("place zero wood".into());
                }
                p.supply.pay(Good::Wood, *quantity)?;
                crate::card_animal_hold::store_wood(p, card_id, *quantity)?;
            }
            FreeAction::CookAnimal {
                animal,
                source,
                quantity,
            } => {
                if *quantity == 0 {
                    return Err("cook zero".into());
                }
                let worth = cook_value(p, *animal).ok_or("no cooking improvement")?;
                take_animals(p, *animal, source, *quantity)?;
                p.supply.food += quantity * worth;
                if *animal == Animal::Sheep {
                    // D036 品種登録 (Breed Registry): converting sheep to food
                    // forfeits its bonus.
                    p.sheep_converted_to_food = true;
                }
            }
            FreeAction::DiscardAnimal {
                animal,
                source,
                quantity,
            } => {
                if *quantity == 0 {
                    return Err("discard zero".into());
                }
                take_animals(p, *animal, source, *quantity)?;
            }
            FreeAction::RearrangeAnimals {
                pasture,
                stables,
                stable_extras,
                pet,
                cards,
            } => {
                rearrange_animals(
                    p,
                    pasture,
                    stables,
                    stable_extras,
                    *pet,
                    cards,
                    &self.card_set.definitions,
                )?;
                // A shrinking space (a field that was sown on, grain that was
                // spent, a pasture that was removed) returns its surplus
                // animals to the general supply immediately.
                crate::card_animal_hold::enforce_capacity(p, &self.card_set.definitions);
            }
            // A card-granted extra "sow" action (e.g. A073 農業用肥料).
            // Planted through `engine::sow` without placing a worker;
            // one granted `sow` is consumed from the actor's store.
            FreeAction::Sow { plantings } => {
                let player = &mut self.public.players[id];
                if !player.granted_actions.iter().any(|a| a.kind == "sow") {
                    return Err("no granted sow action available".into());
                }
                if !can_sow(player) {
                    return Err("cannot sow: no empty field or no grain/vegetable".into());
                }
                if let Some(idx) = player.granted_actions.iter().position(|a| a.kind == "sow") {
                    player.granted_actions.remove(idx);
                }
                sow(player, plantings)?;
                self.dispatch_after_sow(id)?
            }
            FreeAction::RenovateByCard { source_card } => {
                let discount = match source_card.as_str() {
                    "E013" => {
                        let permitted = p.played_cards.iter().any(|id| {
                            self.card_set.definition(id).is_some_and(|card| {
                                card.effects.iter().any(|effect| matches!(
                                    effect,
                                    crate::cards::CardEffect::Passive {
                                        rule: crate::cards::PassiveRule::WorkerFreeClayToStoneRenovation
                                    }
                                ))
                            })
                        });
                        if !permitted {
                            return Err("no worker-free clay-to-stone renovation permission".into());
                        }
                        if p.house != House::Clay {
                            return Err("E013 only renovates a clay house to stone".into());
                        }
                        0
                    }
                    "B128" => {
                        let Some(index) = p.granted_actions.iter().position(|grant| {
                            grant.kind == "renovation" && grant.source_card == "B128"
                        }) else {
                            return Err("no B128 renovation grant available".into());
                        };
                        p.granted_actions.remove(index);
                        2
                    }
                    _ => return Err("card does not grant a renovation".into()),
                };
                if !can_renovate_with_card_discount(p, discount) {
                    return Err("cannot pay renovation cost".into());
                }
                renovate_with_material_discount(p, discount)?;
                crate::cards::after_renovation_effects(&self.card_set, p, workers_placed)?;
            }
            FreeAction::AfterRenovationExchange { source_card } => {
                let Some(index) = p.granted_actions.iter().position(|grant| {
                    grant.kind == "after_renovation_exchange" && grant.source_card == *source_card
                }) else {
                    return Err("no post-renovation exchange available".into());
                };
                let card = self
                    .card_set
                    .definition(source_card)
                    .ok_or("unknown exchange card")?;
                let effect = card
                    .effects
                    .iter()
                    .find_map(|effect| {
                        if let crate::cards::CardEffect::AfterRenovationGrantExchange {
                            give,
                            give_amount,
                            receive,
                            receive_amount,
                            points,
                        } = effect
                        {
                            Some((*give, *give_amount, *receive, *receive_amount, *points))
                        } else {
                            None
                        }
                    })
                    .ok_or("card has no post-renovation exchange")?;
                p.supply.pay(effect.0, effect.1)?;
                p.supply.gain(effect.2, effect.3);
                p.bonus_points = p
                    .bonus_points
                    .checked_add(effect.4)
                    .ok_or("bonus points overflow")?;
                p.granted_actions.remove(index);
            }
        }
        // Same end-of-transaction guarantee as execute_work: any capacity that
        // shrank in this free action (spent grain, removed pasture) has
        // already returned its surplus animals.
        crate::card_animal_hold::enforce_capacity(
            &mut self.public.players[id],
            &self.card_set.definitions,
        );
        Ok(())
    }
}

fn selected_round_space_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    current: u8,
    rounds: &[u8],
) -> Result<crate::cards::CardSet> {
    use crate::cards::{CardEffect, RoundSpaceTargets};
    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        if let CardEffect::OnPlayPlaceOnRoundSpaces { targets, .. } = effect {
            if matches!(
                targets,
                RoundSpaceTargets::ChooseOffsets { .. }
                    | RoundSpaceTargets::ChooseConsecutive { .. }
                    | RoundSpaceTargets::ChooseFutureOdd { .. }
            ) {
                targets.validate_selection(current, rounds)?;
                *targets = RoundSpaceTargets::Absolute(rounds.to_vec());
                selections += 1;
            }
        }
    }
    if selections != 1 {
        return Err("card must have exactly one round-space selection".into());
    }
    Ok(temporary)
}

fn selected_round_space_order_card_set(
    card_set: &crate::cards::CardSet,
    card_id: &str,
    first_payload: crate::model::RoundSpacePayload,
) -> Result<crate::cards::CardSet> {
    use crate::cards::CardEffect;

    let mut temporary = card_set.clone();
    let card = temporary
        .definitions
        .iter_mut()
        .find(|card| card.id == card_id)
        .ok_or("unknown selected card")?;
    let mut selections = 0;
    for effect in &mut card.effects {
        if let CardEffect::OnPlayPlaceAlternatingPayloads {
            rounds,
            first,
            second,
        } = effect
        {
            if first_payload != *first && first_payload != *second {
                return Err("selected round-space payload is not an option".into());
            }
            let (start, alternate) = if first_payload == *first {
                (*first, *second)
            } else {
                (*second, *first)
            };
            let payloads = (0..*rounds)
                .map(|index| if index % 2 == 0 { start } else { alternate })
                .collect();
            *effect = CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: crate::cards::RoundSpaceTargets::Offsets((1..=*rounds).collect()),
                payloads,
                action: None,
                from_supply: false,
            };
            selections += 1;
        }
    }
    if selections != 1 {
        return Err("card must have exactly one alternating round-space choice".into());
    }
    Ok(temporary)
}

fn require_none(d: &Detail) -> Result<()> {
    if !matches!(d, Detail::None) {
        Err("unexpected detail".into())
    } else {
        Ok(())
    }
}
fn plow(p: &mut Player, i: usize) -> Result<()> {
    plow_at(p, i, true)
}

/// Place one field tile on cell `i`. `adjacent` keeps the Farmland
/// action's adjacency rule (a new field must touch an existing one once the
/// player has any); `false` allows a detached field, which C017 新しい畑
/// (Newly-Plowed Field) prints ("it need not be adjacent to another field").
fn plow_at(p: &mut Player, i: usize, adjacent: bool) -> Result<()> {
    if i >= FARM_CELLS || !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return Err("field needs empty tile".into());
    }
    if adjacent
        && p.fields() > 0
        && !neighbors(i)
            .iter()
            .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
    {
        return Err("field must touch existing field".into());
    }
    if crate::cards::future_site_locked(p, i) {
        return Err("future building site locks this space".into());
    }
    p.farm[i].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    take_clay_from_cells(p, &[i]);
    Ok(())
}

/// 耕耘コスト制約のフック。
///
/// `player` が `fields` 枚の畑タイルを新規に配置（耕耘またはカード効果による配置）する直前に
/// 呼び出され、配置に必要なコスト（品物と数量のペア）を返す。基本ゲームでは畑の耕耘自体に
/// コストは発生しないため既定実装は空（無料）を返す。C037 人工丘の集落（1枚の新規畑につき
/// 食料1を支払う）のようなカードは、このフックを介して枚数に応じたコストを課す。
///
/// エンジンは返されたコストを配置前に支払いさせ、支払不能ならアクション全体を失敗させる。
pub fn field_placement_cost(_player: &Player, _fields: u32) -> Result<Vec<(Good, u32)>> {
    // Base game: plowing/gaining a field is free. Card-imposed per-field costs hook here.
    Ok(vec![])
}

/// `n` 枚分の畑配置コストを `player` の供給から支払わせる。コストが無い（基本ゲーム）か、
/// 支払可能なら `Ok(())`、不足なら `Err` を返し、状態は変更しない。
fn pay_field_placement_cost(player: &mut Player, fields: u32) -> Result<()> {
    let cost = field_placement_cost(player, fields)?;
    for (good, amount) in cost {
        player.supply.pay(good, amount)?;
    }
    Ok(())
}

/// Deterministic on-play field placement for `CardEffect::OnPlayPlowField`
/// (A002 移動耕作 / B068 マメ畑 / C017 新しい畑). Cells are scanned in index
/// order and the first legal one is used: empty, no stable, and — unless
/// `adjacent` is false — adjacent to an existing field whenever the
/// player already has one (the same placement vocabulary the Farmland action
/// uses). `vegetable_only` records the placed field in
/// `Player::vegetable_only_fields` (B068 マメ畑: the card becomes a field
/// where only vegetables can be planted). The play executor cannot represent
/// a play-time pause (the same constraint `auto_animal_plan` works around),
/// so the cell choice is derived from the board instead of asked for; if no
/// legal cell remains before all `fields` are placed, the whole operation
/// fails with `Err("no empty cell available for plowing")`: fields already
/// placed stand (partial placement — the caller owns transaction/rollback,
/// and the play path aborts the play on error).
/// Returns the number of fields actually placed (equals `fields` on `Ok`).
pub fn auto_plow_fields(
    p: &mut Player,
    fields: u32,
    adjacent: bool,
    vegetable_only: bool,
) -> Result<u32> {
    // 耕耘コスト制約：枚数分の配置コストを事前に支払う。基本ゲームは無料。
    pay_field_placement_cost(p, fields)?;
    let mut placed = 0;
    for _ in 0..fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            matches!(p.farm[i].tile, Tile::Empty)
                && !p.farm[i].stable
                && (!adjacent
                    || p.fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. })))
        }) else {
            return Err("no empty cell available for plowing".into());
        };
        plow_at(p, cell, adjacent)?;
        if vegetable_only {
            p.vegetable_only_fields.insert(cell);
        }
        placed += 1;
    }
    Ok(placed)
}

/// Up-to variant of [`auto_plow_fields`] for 「畑2つまで耕せる」-style
/// effects (A020) and the action-less round-start field deliveries
/// (A019/B020, `RoundSpacePayload::FieldTile`): places fields in farm
/// order while legal cells remain and stops early instead of failing
/// when the farm cannot take all `fields`. The printed cards are
/// permissive (置ける / 耕せる), so a full farm simply places fewer
/// fields. Planning runs on a copy first: a candidate cell that
/// [`plow_at`] rejects (e.g. a future building site lock) is skipped
/// rather than aborting the placement, and the planned cells are then
/// applied to the real player in the same deterministic farm order.
/// Never marks vegetable-only fields (A020 has no such printed
/// restriction). Returns the number of fields actually placed.
pub fn auto_plow_up_to_fields(p: &mut Player, fields: u32, adjacent: bool) -> Result<u32> {
    let mut preview = p.clone();
    let mut planned_cells = Vec::new();
    let mut excluded = [false; FARM_CELLS];
    while (planned_cells.len() as u32) < fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            !excluded[i]
                && matches!(preview.farm[i].tile, Tile::Empty)
                && !preview.farm[i].stable
                && (!adjacent
                    || preview.fields() == 0
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(preview.farm[j].tile, Tile::Field { .. })))
        }) else {
            break;
        };
        if plow_at(&mut preview, cell, adjacent).is_ok() {
            planned_cells.push(cell);
        } else {
            excluded[cell] = true;
        }
    }
    for cell in &planned_cells {
        plow_at(p, *cell, adjacent)?;
    }
    Ok(planned_cells.len() as u32)
}

fn grow(p: &mut Player, room_only: bool) -> Result<()> {
    // One growth rule for the whole engine: `Player::grow_family` owns the
    // five-person cap and the empty-housing check (rooms + B010 extra housing
    // + A085 Homekeeper capacity, see `Player::empty_rooms`). The action
    // validation contract keeps its single generic message.
    p.grow_family(room_only)
        .map_err(|_| "family growth not permitted".to_string())
}
pub fn sow(p: &mut Player, assignments: &[Plant]) -> Result<()> {
    let mut visited = BTreeSet::new();
    for a in assignments {
        if a.cell >= FARM_CELLS
            || !visited.insert(a.cell)
            || !matches!(
                p.farm[a.cell].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            )
        {
            return Err("invalid empty field".into());
        }
        // B068 マメ畑 (Beanfield): the field the card becomes accepts only
        // vegetables, so grain is rejected here — the same choke point the
        // GrainUtilization / Cultivation sow actions go through.
        if a.crop == Crop::Grain && p.vegetable_only_fields.contains(&a.cell) {
            return Err("only vegetables may be planted on this field".into());
        }
        let good = match a.crop {
            Crop::Grain => Good::Grain,
            Crop::Vegetable => Good::Vegetable,
        };
        // B115 板金工の親方: the player MAY place 1 additional crop of the sown type
        // on each field. The choice is per field (a.extra).
        let extra = if a.extra && p.extra_sow_crop_per_field > 0 {
            1
        } else {
            0
        };
        p.supply.pay(good, 1 + extra)?;
        let base = if a.crop == Crop::Grain { 3 } else { 2 };
        p.farm[a.cell].tile = Tile::Field {
            crop: Some(a.crop),
            remaining: base + extra as u8,
        };
    }
    Ok(())
}

struct PurchaseArgs<'a> {
    instant_bake: u32,
    allocation: Option<&'a [BakeAllocation]>,
    mode: PurchaseMode,
}
/// D026 / E024 passive: may a played card let the owner build `improvement`
/// with a Minor Improvement (MeetingPlace) action? Queried from played card
/// definitions only — no persistent Player state.
/// D026 (`joinery_and_well_only = true`): Joinery and Well only.
/// E024 (`joinery_and_well_only = false`): any major improvement.
fn major_improvement_allowed_via_minor(
    card_set: &crate::cards::CardSet,
    played_cards: &[String],
    improvement: Improvement,
) -> bool {
    played_cards.iter().any(|card_id| {
        card_set.definition(card_id).is_some_and(|card| {
            card.effects.iter().any(|e| {
                if let crate::cards::CardEffect::Passive {
                    rule:
                        crate::cards::PassiveRule::AllowMajorViaMinor {
                            joinery_and_well_only,
                        },
                } = e
                {
                    if *joinery_and_well_only {
                        matches!(improvement, Improvement::Joinery | Improvement::Well)
                    } else {
                        true
                    }
                } else {
                    false
                }
            })
        })
    })
}

fn buy_improvement(
    p: &mut Player,
    market: &mut Vec<Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    item: Improvement,
    options: PurchaseArgs<'_>,
) -> Result<()> {
    let PurchaseArgs {
        instant_bake,
        allocation,
        mode,
    } = options;
    let pos = market
        .iter()
        .position(|&x| x == item)
        .ok_or("improvement unavailable")?;
    let is_hearth = matches!(item, Improvement::Hearth4 | Improvement::Hearth5);
    let exchange = match mode {
        PurchaseMode::Pay => None,
        PurchaseMode::Auto if is_hearth => p
            .improvements
            .iter()
            .copied()
            .find(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3)),
        PurchaseMode::Auto => None,
        PurchaseMode::Exchange(old) => {
            if !is_hearth
                || !matches!(old, Improvement::Fireplace2 | Improvement::Fireplace3)
                || !p.improvements.contains(&old)
            {
                return Err("invalid Fireplace-to-Hearth exchange".into());
            }
            Some(old)
        }
    };
    if let Some(old) = exchange {
        let index = p
            .improvements
            .iter()
            .position(|&i| i == old)
            .expect("validated exchange");
        p.improvements.remove(index);
        market.push(old);
    } else {
        let costs = payable_major_cost(p, item)
            .ok_or_else(|| "cannot pay major improvement cost".to_string())?;
        for (good, n) in costs {
            p.supply.pay(good, n)?;
        }
    }
    market.remove(pos);
    p.improvements.push(item);
    if item == Improvement::Well {
        for r in round + 1..=14u8.min(round.saturating_add(5)) {
            delayed_well.entry(r).or_default().push(p.id);
            well_food_schedule.entry(r).or_default().push(p.id);
        }
    }
    if (instant_bake > 0 || allocation.is_some_and(|a| !a.is_empty()))
        && !matches!(item, Improvement::ClayOven | Improvement::StoneOven)
    {
        return Err("only ovens grant immediate bake".into());
    }
    if let Some(plan) = allocation {
        bake_allocated(p, plan)?;
    } else {
        bake_bread(p, instant_bake)?;
    }
    Ok(())
}

#[cfg(test)]
mod advanced_fencing_and_baking_tests;

#[cfg(test)]
mod stable_building_rule_tests;

#[cfg(test)]
mod m6_passive_engine_tests;

/// Boundary tests for the B013/B126 room-cost ruling (2026-11-20 static
/// review #386/#387, implementation-side card): both cards are a FIXED
/// REPLACEMENT of the room material count — B013 makes wooden rooms cost
/// exactly 2 wood + 2 reeds, B126 makes a room cost exactly 3 of the current
/// house material + 2 reeds — never a discount of the base value. The tests
/// pin the payment at two different base room costs (2 wood / 3 wood), the
/// clay-room exclusion for B013, the payer (owner's own supply), the card
/// destination (played area, passive persists) and the firing point (from
/// play onward, not before).
#[cfg(test)]
mod b013_b126_room_cost_replacement_tests;

#[cfg(test)]
mod m6_extra_passive_engine_tests;

#[cfg(test)]
mod grow_with_minor_regression_tests;
#[cfg(test)]
mod m6_bake_detection_tests;

#[cfg(test)]
mod audit_p2_1_exhaustive_tests;

#[cfg(test)]
mod plow_up_to_tests;

#[cfg(test)]
mod p1_tests {
    include!("p1_tests.rs");
}

#[cfg(test)]
mod renovation_followup_tests {
    include!("renovation_followup_tests.rs");
}

/// 2026-11-20 static review boundary tests (#386/#387 triage, implementation
/// card 3/4): B095 (Master Bricklayer). The official text discounts the stone
/// cost of MAJOR improvements by the number of rooms built FROM the initial
/// house, so the initial 2-room wooden house never counts. Boundaries 0/1/3
/// built rooms must move the Well's stone cost 3 -> 2 -> 0 (saturated); the
/// discount must not apply without the card, must not leak into renovations,
/// and a real purchase must pay the discounted stone from the owner's own
/// supply while the improvement lands in the owner's improvements.
#[cfg(test)]
mod b095_major_stone_discount_boundary_tests;

pub(crate) fn action_accommodated_all_accumulated_animals(action: &Action) -> bool {
    matches!(
        action.space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    ) && matches!(
        &action.detail,
        Detail::Animals(plan)
            if plan.cook == 0
                && plan.discard == 0
                && (plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
                    + plan.to_stables.len() as u32
                    + plan.to_cards.iter().map(|x| x.quantity).sum::<u32>()
                    + u32::from(plan.pet))
                    > 0
    )
}

#[cfg(test)]
mod renovation_cost_trigger_card_tests {
    use super::*;
    use crate::cards::{
        verified_band_b_cards, verified_band_c_cards, verified_band_e_cards,
        verified_basic_card_set, CardSet,
    };

    fn game_with(ids: &[&str]) -> Game {
        let mut definitions = Vec::new();
        let pools = [
            verified_basic_card_set(2).unwrap().definitions,
            verified_band_b_cards(),
            verified_band_c_cards(),
            verified_band_e_cards(),
        ];
        for id in ids {
            let card = pools
                .iter()
                .flat_map(|pool| pool.iter())
                .find(|card| card.id == *id)
                .unwrap_or_else(|| panic!("missing card {id}"))
                .clone();
            definitions.push(card);
        }
        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(CardSet { definitions });
        game.public.players[0].played_cards = ids.iter().map(|id| (*id).to_string()).collect();
        game
    }

    #[test]
    fn a037_accept_and_decline_windows_are_atomic() {
        let mut game = game_with(&["A037"]);
        let p = &mut game.public.players[0];
        p.supply.wood = 2;
        crate::cards::after_renovation_effects(&game.card_set, p, 1).unwrap();
        let before = p.clone();
        game.apply_free(
            0,
            FreeAction::AfterRenovationExchange {
                source_card: "A037".into(),
            },
        )
        .unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.supply.wood, before.supply.wood - 1);
        assert_eq!(p.supply.grain, before.supply.grain + 1);
        assert_eq!(p.bonus_points, before.bonus_points + 1);
        assert!(game
            .apply_free(
                0,
                FreeAction::AfterRenovationExchange {
                    source_card: "A037".into(),
                },
            )
            .is_err());
    }

    #[test]
    fn c119_counts_workers_on_worker_free_renovation() {
        let mut game = game_with(&["C119", "E013"]);
        game.public.workers_placed[0] = 2;
        let p = &mut game.public.players[0];
        p.house = House::Clay;
        p.supply.stone = 2;
        p.supply.reed = 1;
        game.apply_free(
            0,
            FreeAction::RenovateByCard {
                source_card: "E013".into(),
            },
        )
        .unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.house, House::Stone);
        assert_eq!(p.supply.wood, 2);
    }

    #[test]
    fn b128_discount_is_shared_by_legality_and_payment_and_consumed_once() {
        let mut game = game_with(&["B128"]);
        let p = &mut game.public.players[0];
        p.house = House::Clay;
        p.supply.stone = 0; // two rooms minus B128's discount two
        p.supply.reed = 1;
        p.granted_actions.push(crate::model::GrantedAction {
            kind: "renovation".into(),
            source_card: "B128".into(),
        });
        game.apply_free(
            0,
            FreeAction::RenovateByCard {
                source_card: "B128".into(),
            },
        )
        .unwrap();
        assert_eq!(game.public.players[0].house, House::Stone);
        assert!(game
            .apply_free(
                0,
                FreeAction::RenovateByCard {
                    source_card: "B128".into(),
                },
            )
            .is_err());
    }

    #[test]
    fn e013_requires_clay_house_and_pays_normal_cost() {
        let mut game = game_with(&["E013"]);
        let p = &mut game.public.players[0];
        p.house = House::Clay;
        p.supply.stone = 2;
        p.supply.reed = 1;
        game.apply_free(
            0,
            FreeAction::RenovateByCard {
                source_card: "E013".into(),
            },
        )
        .unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.house, House::Stone);
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.reed, 0);
    }
}
