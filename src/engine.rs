//! Transactional rule application. Detail policies live outside this module.
mod construction;
use construction::*;
pub(crate) use construction::{
    build_free_stable, build_room_with_reed_discount, build_rooms_batch, build_stable_with_wood,
    can_build_room_with_reed_discount, can_renovate_with_cost, default_room_build_sites,
    free_stable_site_candidates, renovate_with_cost, renovation_target, room_build_candidates,
    stable_site_available, take_clay_from_cells,
};
mod fencing;
use fencing::*;
pub(crate) use fencing::{
    build_free_single_cell_pasture, build_specified_pasture, free_single_cell_pasture_candidates,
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
use crate::card_events::dispatch_play_with_accumulations;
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
    /// Sow onto a card field (special field cards: D025, B113, B141, D075,
    /// E068, E069, E070, E072, E080). Pays Good::Wood/Good::Stone from supply
    /// for wood/stone fields; grain/vegetable fields pay their crop.
    SowCardField {
        field: usize,
        good: crate::model::SowableGood,
    },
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
    },
    /// All affected pastures are replaced by these regions; occupancy is explicit.
    FenceDetailed {
        pastures: Vec<Vec<usize>>,
        occupancy: Vec<PastureOccupancy>,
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
    /// Card-driven anytime exchange (`CardEffect::AnytimeExchange`, e.g. B080):
    /// resolves `option` of the played card's anytime exchange effect.
    /// Appended at the enum tail so existing serde variants and replay hashes
    /// remain unchanged.
    CardExchange {
        card_id: String,
        option: usize,
    /// Anytime free action: pay the card's defined cost to pop and gain the
    /// top token from a LIFO card stack (e.g. A102 Grocer, B083 Muddy Puddles).
    TakeTopFromCardStack {
        card_id: String,
    },
    /// Anytime free action: pay the card's defined price to take 1 matching
    /// token from a multiset card stack (e.g. D114 Seed Trader).
    BuyFromCardStack {
        card_id: String,
        token: crate::card_stack::CardStackToken,
    },
    /// Anytime free action: place 1 unique supply good onto a card's multiset
    /// stack to gain the card's defined reward (e.g. D124 Emissary).
    DepositUniqueToCardStack {
        card_id: String,
        good: Good,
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
    },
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

fn can_sow(p: &Player) -> bool {
    p.farm
        .iter()
        .any(|c| matches!(c.tile, Tile::Field { crop: None, .. }))
        && (p.supply.grain > 0 || p.supply.vegetable > 0)
}
fn can_buy(p: &Player, market: &[Improvement]) -> bool {
    market.iter().any(|&i| {
        affordable(p, i)
            || i.is_cooking()
                && matches!(i, Improvement::Hearth4 | Improvement::Hearth5)
                && p.improvements
                    .iter()
                    .any(|c| matches!(c, Improvement::Fireplace2 | Improvement::Fireplace3))
    })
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
    /// Apply pre-placement (`trigger: before_worker_space`) card effects
    /// immediately before `execute_work`.
    pub(crate) fn apply_pre_work_card_effects(
        &mut self,
        player: usize,
        action: &Action,
        allow_pause: bool,
    ) -> std::result::Result<(Transition, Option<crate::pending::ChainStep>), String> {
        if !self.card_set.enabled() {
            return Ok((Transition::Completed, None));
        }
        let result = crate::card_events::dispatch_before_worker(
            &self.card_set,
            player,
            action.space,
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
            allow_pause,
            &mut self.public.well_food_schedule,
            self.public.workers_placed[player] + 1,
        )?;
        if let Transition::Paused(_) = result {
            return Ok((result, Some(crate::pending::ChainStep::BeforeWorker)));
        }
        Ok((Transition::Completed, None))
    }

    pub(crate) fn apply_post_work_card_effects(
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
        // If `execute_work` emitted a pending decision during card play
        // (e.g., `CardEffect::OnPlayChoice`), pause immediately before running
        // the post-work chain so the player resolves the on-play choice first.
        if let Some(pending) = self.pending.take() {
            return Ok((
                Transition::Paused(Box::new(pending)),
                Some(crate::pending::ChainStep::OnPlay),
            ));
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
        // Field-gained trigger: fires whenever this action added one or more
        // new field tiles (Farmland, Cultivation, OnPlayPlowField, etc.).
        let fields_gained =
            crate::card_events::count_new_fields(&previous.farm, &self.public.players[player].farm);
        if fields_gained > 0 {
            let result = crate::card_events::dispatch_after_field_gained(
                &self.card_set,
                player,
                &mut self.public.players[player],
                fields_gained,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                None,
            )?;
            if let Transition::Paused(_) = result {
                return Ok((result, Some(crate::pending::ChainStep::AfterFieldGained)));
            }
        }
        // Room-construction trigger (`trigger: after_room_construction`): fires
        // whenever this action added at least 1 room (e.g. FarmExpansion).
        if self.public.players[player].rooms() > previous.rooms() {
            let result = crate::card_events::dispatch_after_room_construction(
                &self.card_set,
                player,
                previous,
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
                allow_pause,
            )?;
            if let Transition::Paused(_) = result {
                return Ok((
                    result,
                    Some(crate::pending::ChainStep::AfterRoomConstruction),
                ));
            }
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
        crate::card_events::dispatch_after_worker_card_stacks(
            &self.card_set,
            player,
            action.space,
            &mut self.public.players,
            previous,
            &mut self.public.card_stacks,
        )?;
        // Drain any `grant_action` requests queued during this action (on-play,
        // after-worker, or cross-player after-worker) into a stamped pending
        // decision through the standard pause/resume pipeline.
        if let Some(grant_decision) = self.take_grant_pending(player) {
            return Ok((
                Transition::Paused(Box::new(grant_decision)),
                Some(crate::pending::ChainStep::AfterWorker),
            ));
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
        // A026 Sleeping Corner: the "Wish for Children" space —
        // FamilyGrowthWithRoom (Basic Wish for Children, room required) only.
        // "Urgent Wish for Children" / ModestFamilyGrowth is a different action
        // space and is not covered by 「子供がほしい」. The single occupant must
        // be ANOTHER player (occupied_by_others: true) — re-entering a space
        // the owner's own worker occupies is the base rule's double use.
        let sleeping_target = me.has_sleeping_corner
            && self
                .public
                .space_occupants
                .get(&Space::FamilyGrowthWithRoom)
                .copied()
                .unwrap_or(0)
                == 1
            && self
                .public
                .space_occupant_owner
                .get(&Space::FamilyGrowthWithRoom)
                .copied()
                != Some(self.public.active_player);
        let sleeping_target = sleeping_target.then_some(Space::FamilyGrowthWithRoom);
        // Already-used spaces this player may still enter this round via A025/A026.
        for target in [bassinet_target, sleeping_target].into_iter().flatten() {
            if !list.contains(&target) {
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
            // A026 Sleeping Corner: the Wish-for-Children space with one occupant.
            let sleeping_corner_allows = Some(s) == sleeping_target && occupied == 1;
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
                Space::GrainUtilization => {
                    can_sow(me)
                        || can_bake(me)
                        || self.can_unlock_bake_before_work(self.public.active_player)
                }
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
                Space::FamilyGrowthWithRoom => {
                    me.family < 5
                        && me.rooms()
                            + usize::from(me.extra_housing)
                            + usize::from(me.homekeeper_extra_capacity())
                            > me.family as usize
                }
                Space::FamilyGrowthNoRoom => me.family < 5,
                Space::ModestFamilyGrowth => {
                    self.public.round >= 5
                        && me.family < 5
                        && me.rooms()
                            + usize::from(me.extra_housing)
                            + usize::from(me.homekeeper_extra_capacity())
                            > me.family as usize
                }
                Space::Cultivation => available_field(me) || can_sow(me),
                Space::HouseRedevelopment | Space::FarmRedevelopment => can_renovate(me),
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
        // The occupant must be ANOTHER player: the Bassinet covers a space
        // "occupied by exactly one other player"; the owner's own first
        // placement can never qualify (official text: 他のプレイヤーが1人で
        // 使っている場合).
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
        *self.public.space_occupants.entry(space).or_default() += 1;
        self.public
            .worker_placements
            .push(crate::model::WorkerPlacement {
                player,
                space,
                newborns: 0,
            });
        self.public.workers_placed[player] += 1;
        self.public.last_work_taken = None;
    }

    pub(crate) fn update_placement_newborns(
        &mut self,
        player: usize,
        space: Space,
        previous_newborns: u8,
    ) {
        let newborns = self.public.players[player]
            .newborns
            .saturating_sub(previous_newborns);
        if let Some(placement) = self
            .public
            .worker_placements
            .iter_mut()
            .rev()
            .find(|placement| placement.player == player && placement.space == space)
        {
            placement.newborns = newborns;
        }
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
        // The single occupant must be a DIFFERENT player: both official texts
        // cover a space "another player is using alone" (A025: 他のプレイヤー
        // が1人で使っている最初の累積でないアクションスペース, A026: 他のプレイ
        // ヤーの労働者がいる), and the base rule (2016 Lookout p.8) already
        // forbids using one space twice in a work phase. A re-entry by the
        // first occupant themselves is therefore never a share.
        if self.public.space_occupant_owner.get(&space).copied() == Some(player) {
            return false;
        }
        if me.has_sleeping_corner && space == Space::FamilyGrowthWithRoom {
            return true;
        }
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
    fn dispatch_home_stage(&mut self, stage: crate::cards::HomeStage) -> Result<()> {
        crate::card_events::dispatch_timed_phase_with_accumulations(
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
            stage.into(),
            self.public.start_player,
            &self.public.worker_placements,
        )?;
        Ok(())
    }

    pub(crate) fn prepare_home_phase(&mut self) -> Result<()> {
        for player in &mut self.public.players {
            player.supply.track_work_materials = false;
        }
        if self.card_set.enabled() {
            self.dispatch_work_phase_end()?;
            for stage in [
                crate::cards::HomeStage::Start,
                crate::cards::HomeStage::Return,
                crate::cards::HomeStage::AfterReturn,
                crate::cards::HomeStage::AfterHome,
            ] {
                self.dispatch_home_stage(stage)?;
            }
        }
        Ok(())
    }

    fn dispatch_round_end(&mut self) -> Result<()> {
        self.dispatch_home_stage(crate::cards::HomeStage::RoundEnd)
    }

    /// B117 情報屋 / B160 飲み屋の亭主: dispatch the end-of-work-phase trigger
    /// for every player (`card_events::dispatch_work_phase_end`). Called by
    /// `next_worker_or_round` once the round's quota is filled, before the
    /// harvest begins.
    fn dispatch_work_phase_end(&mut self) -> Result<()> {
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
        let mut transition =
            probe.apply_with_plans(action.clone(), None, None, &SimpleHarvestDetails)?;
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Transition::Paused(ref pending) = transition else {
                return Ok(());
            };
            let is_before_worker = matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork { resume, .. }
                    if resume.step == crate::pending::ChainStep::BeforeWorker
            );
            if !is_before_worker {
                return Ok(());
            }
            let Some(default) = pending.kind.default_resolution() else {
                return Ok(());
            };
            transition = probe.resolve_pending_and_resume(default)?;
        }
        Ok(())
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
                && (me.grid_fields() == 0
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
    pub fn apply_with_plans(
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
        // Before-work card triggers (e.g., D017 Drill Harrow, D066 陶磁器).
        // Runs BEFORE `execute_work` so the action sees the modified board/supply.
        if next.card_set.enabled() {
            if let Some((before_decision, next_stage, next_owner, next_card_index)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &action,
                    &next.public.players,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    crate::pending::BeforeWorkStage::Actor,
                    0,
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
                        next_stage,
                        next_owner,
                        next_card_index,
                        &action,
                        &forced,
                        &forced_breeding,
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
                    next_stage,
                    next_owner,
                    next_card_index,
                    &action,
                    &forced,
                    &forced_breeding,
                    before,
                    record,
                );
            }
        }
        let (pre_transition, pre_pause_step) =
            next.apply_pre_work_card_effects(player, &action, allow_pause)?;
        match pre_transition {
            Transition::Completed => {}
            Transition::Paused(pending) if !allow_pause => {
                let Some(default) = pending.kind.default_resolution() else {
                    return Err(
                        "action paused on a pending decision; apply cannot represent an                          interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                            .into(),
                    );
                };
                let original = self.clone();
                self.commit_pause_decision(
                    next,
                    pending,
                    player,
                    &action,
                    &forced,
                    &forced_breeding,
                    pre_pause_step,
                    before,
                    record,
                )?;
                let mut transition = match self.resolve_pending_and_resume(default) {
                    Ok(t) => t,
                    Err(err) => {
                        *self = original;
                        return Err(err);
                    }
                };
                for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
                    let Transition::Paused(ref second) = transition else {
                        return Ok(transition);
                    };
                    let Some(next_default) = second.kind.default_resolution() else {
                        *self = original;
                        return Err(
                            "action paused on a pending decision; apply cannot represent an                              interrupt — use apply_with_plans and Game::resolve_pending_and_resume"
                                .into(),
                        );
                    };
                    transition = match self.resolve_pending_and_resume(next_default) {
                        Ok(t) => t,
                        Err(err) => {
                            *self = original;
                            return Err(err);
                        }
                    };
                }
                *self = original;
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
                    pre_pause_step,
                    before,
                    record,
                )?;
                return Ok(transition);
            }
        }
        let pre_work_player = next.public.players[player].clone();
        let pre_accumulations = next.public.accumulations.clone();
        let pre_animal_accumulations = next.public.animal_accumulations.clone();
        let pre_native = next
            .public
            .accumulations
            .get(&action.space)
            .copied()
            .unwrap_or(0);
        let pre_animals = next
            .public
            .animal_accumulations
            .get(&action.space)
            .copied()
            .unwrap_or(0);
        next.public.last_work_taken = Some((pre_native, pre_animals));
        next.execute_work(player, &action)?;
        let (card_transition, pause_step) = next.apply_post_work_card_effects(
            player,
            &action,
            &pre_work_player,
            allow_pause,
            &pre_accumulations,
            &pre_animal_accumulations,
        )?;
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
                let mut transition = self.resolve_pending_and_resume(default)?;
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
                    transition = self.resolve_pending_and_resume(next_default)?;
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
        next.update_placement_newborns(player, action.space, self.public.players[player].newborns);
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
                preview.prepare_home_phase()?;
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
            preview.prepare_home_phase()?;
            preview.harvest_fields()?;
            preview.feed_after_fields(harvest_plans.as_deref().expect("feeding plans"))?;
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
    /// Returns true if `player` owns a `before_bake_bread` card (B067 手押し台車,
    /// D066 陶磁器) that can supply grain before baking AND the player owns a
    /// baking improvement, unlocking `Space::GrainUtilization` even with 0 grain.
    fn can_unlock_bake_before_work(&self, player: usize) -> bool {
        if !self.card_set.enabled() {
            return false;
        }
        let me = &self.public.players[player];
        let has_bake_imp = me.improvements.iter().any(|i| {
            matches!(
                i,
                Improvement::Fireplace2
                    | Improvement::Fireplace3
                    | Improvement::Hearth4
                    | Improvement::Hearth5
                    | Improvement::ClayOven
                    | Improvement::StoneOven
            )
        });
        if !has_bake_imp {
            return false;
        }
        let accum_workers = self.count_player_workers_on_accumulation_spaces(player);
        me.played_cards.iter().any(|cid| {
            self.card_set.definition(cid).is_some_and(|def| {
                def.effects.iter().any(|eff| match eff {
                    crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                        good,
                        amount,
                    } => *good == Good::Grain && *amount > 0 && accum_workers > 0,
                    crate::cards::CardEffect::BeforeBakeOptionalExchange {
                        pay_good,
                        pay_amount,
                        gain_good,
                        gain_amount,
                    } => {
                        *gain_good == Good::Grain
                            && *gain_amount > 0
                            && me.supply.get(*pay_good) >= *pay_amount
                    }
                    _ => false,
                })
            })
        })
    }

    /// Apply mandatory `before_bake_bread` effects (e.g. B067 手押し台車) for
    /// `player` immediately before a Bake Bread action executes.
    fn apply_before_bake_gains_for(&mut self, player: usize) -> Result<()> {
        let accum_workers = self.count_player_workers_on_accumulation_spaces(player);
        crate::card_events::apply_before_bake_gains(
            &self.card_set,
            &mut self.public.players[player],
            accum_workers,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
        )
    }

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
                "Before" => crate::card_events::TriggerPhase::Before,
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
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        next_card_index: usize,
        action: &Action,
        forced: &Option<Vec<FeedingPlan>>,
        forced_breeding: &Option<Vec<BreedingPlan>>,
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
            stage,
            next_owner,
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
        stage: crate::pending::BeforeWorkStage,
        next_owner: usize,
        next_card_index: usize,
        completion: crate::pending::WorkCompletion,
    ) -> Result<Transition> {
        let mut next = self.clone();
        if next.card_set.enabled() {
            if let Some((mut decision, next_stage, next_next_owner, next_idx)) =
                crate::card_events::dispatch_before_work_step(
                    &next.card_set,
                    player,
                    &completion.action,
                    &next.public.players,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &mut next.public.card_uses_game,
                    &next.card_use_limits,
                    stage,
                    next_owner,
                    next_card_index,
                )?
            {
                let decision_id = next.next_decision_id;
                next.next_decision_id += 1;
                decision.id = decision_id;
                decision.state_hash_before = next.state_hash();
                decision.continuation = crate::pending::Continuation::BeforeWork {
                    player,
                    stage: next_stage,
                    next_owner: next_next_owner,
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
        let (pre_transition, _) = next.apply_pre_work_card_effects(id, action, false)?;
        let mut pre_transition = pre_transition;
        while let Transition::Paused(ref pending) = pre_transition {
            let Some(resolution) = pending.kind.default_resolution() else {
                return Err("preview cannot handle paused decision".into());
            };
            let hash = next.state_hash();
            if let Some(p) = next.pending.as_mut() {
                p.state_hash_before = hash;
            }
            next.resolve_pending(resolution)?;
            pre_transition = Transition::Completed;
        }
        let pre_work_player = next.public.players[id].clone();
        let pre_accumulations = next.public.accumulations.clone();
        let pre_animal_accumulations = next.public.animal_accumulations.clone();
        next.execute_work(id, action)?;
        let (transition, _) = next.apply_post_work_card_effects(
            id,
            action,
            &pre_work_player,
            false,
            &pre_accumulations,
            &pre_animal_accumulations,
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
        next.update_placement_newborns(id, action.space, self.public.players[id].newborns);
        next.prepare_home_phase()?;
        next.harvest_fields()?;
        if let Some(plans) = feeding {
            next.feed_after_fields(plans)?;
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

    /// Bounded candidate list of card-driven anytime exchanges `player` may
    /// trigger right now. Every returned entry is independently re-validated
    /// by `apply_free`.
    pub fn available_card_free_actions(&self, player: usize) -> Vec<FreeAction> {
        use crate::cards::{AnytimeFrequency, CardEffect};
        if self.public.finished || self.pending.is_some() || player >= self.public.players.len() {
            return Vec::new();
        }
        let p = &self.public.players[player];
        let round = self.public.round;
        let mut out = Vec::new();
        for card_id in &p.played_cards {
            let Some(card) = self.card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AnytimeExchange { options, frequency } = effect else {
                    continue;
                };
                let exhausted = match frequency {
                    AnytimeFrequency::OncePerRound => {
                        self.public.card_uses.get(card_id).copied().unwrap_or(0) >= 1
                    }
                    AnytimeFrequency::OncePerGame => {
                        self.public
                            .card_uses_game
                            .get(card_id)
                            .copied()
                            .unwrap_or(0)
                            >= 1
                    }
                    AnytimeFrequency::EachTime => false,
                };
                if exhausted {
                    continue;
                }
                for (index, opt) in options.iter().enumerate() {
                    let mut needed_goods: BTreeMap<Good, u32> = BTreeMap::new();
                    for &(good, amount) in &opt.give {
                        *needed_goods.entry(good).or_insert(0) += amount;
                    }
                    let goods_ok = needed_goods
                        .iter()
                        .all(|(&good, &amount)| p.supply.get(good) >= amount);
                    let mut needed_animals: BTreeMap<Animal, u32> = BTreeMap::new();
                    for &animal in &opt.give_animals {
                        *needed_animals.entry(animal).or_insert(0) += 1;
                    }
                    let animals_ok = needed_animals
                        .iter()
                        .all(|(&animal, &count)| count_animals_on_farm(p, animal) >= count);
                    let reserve_ok = opt.reserve.as_ref().is_none_or(|reserve| {
                        reserve
                            .offsets
                            .iter()
                            .any(|&offset| u32::from(round) + u32::from(offset) <= 14)
                    });
                    if goods_ok && animals_ok && reserve_ok {
                        out.push(FreeAction::CardExchange {
                            card_id: card_id.clone(),
                            option: index,
                        });
                    }
                }
            }
        }
        out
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
                // (if any) to match the original game's resume behavior.
                self.resolve_pending_and_resume(resolution).map(|_| ())?;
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
                        crate::card_events::load_card_stacks_on_play(
                            &self.card_set,
                            player,
                            card_id,
                            &mut self.public.card_stacks,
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
        if let Some(consec_player) = self.public.consecutive_turn_player.take() {
            if consec_player < n
                && self.public.workers_placed[consec_player] < self.public.work_quota[consec_player]
            {
                self.public.active_player = consec_player;
                return Ok(());
            }
        }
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
        self.prepare_home_phase()?;
        if HARVEST_ROUNDS.contains(&self.public.round) {
            // D098 交渉使節 (Transactor): immediately before the final harvest at
            // the end of round 14, take all building resources left on the board.
            if self.public.round == 14 && self.card_set.enabled() {
                for offset in 0..n {
                    let pid = (self.public.start_player + offset) % n;
                    let has_transactor = self.public.players[pid].played_cards.iter().any(|cid| {
                        self.card_set.definition(cid).is_some_and(|def| {
                            def.effects.iter().any(|e| {
                                matches!(
                                    e,
                                    crate::cards::CardEffect::BeforeFinalHarvestTakeAllBoardBuildingResources
                                )
                            })
                        })
                    });
                    if has_transactor {
                        let taken = self
                            .public
                            .take_all_building_resources_from_board(self.config.players);
                        for (good, amount) in taken {
                            self.public.players[pid].supply.gain(good, amount);
                        }
                    }
                }
            }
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
                        crate::card_events::load_card_stacks_on_play(
                            &self.card_set,
                            id,
                            card_id,
                            &mut self.public.card_stacks,
                        )?;
                        // Post-play pass (C006/C007 `PostPlayPassLeft`): pass
                        // the card to the left neighbor's hand.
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
                        crate::card_events::load_card_stacks_on_play(
                            &self.card_set,
                            id,
                            card_id,
                            &mut self.public.card_stacks,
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
                        ) {
                            return Err(format!(
                                "{improvement:?} is not allowed on MeetingPlace without a matching played passive"
                            ));
                        }
                        if *instant_bake > 0 {
                            self.apply_before_bake_gains_for(id)?;
                        }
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
                crate::card_events::load_card_stacks_on_play(
                    &self.card_set,
                    id,
                    card_id,
                    &mut self.public.card_stacks,
                )?;
                self.apply_on_play_space_goods(id, card_id);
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
                    (2, Detail::None) => p.supply.gain(Good::Stone, 1),
                    (3, Detail::MarketChoice(Good::Reed)) => p.supply.gain(Good::Reed, 1),
                    (3, Detail::MarketChoice(Good::Stone)) => p.supply.gain(Good::Stone, 1),
                    (4, Detail::None) => {
                        p.supply.gain(Good::Reed, 1);
                        p.supply.gain(Good::Stone, 1);
                    }
                    _ => return Err("incorrect resource market selection".into()),
                }
                p.supply.food += 1;
            }
            Space::Farmland => {
                if let Detail::Plow { cell } = detail {
                    plow(p, *cell)?
                } else {
                    return Err("plow details required".into());
                }
            }
            Space::FarmExpansion => {
                if let Detail::Build { rooms, stables } = detail {
                    if rooms.is_empty() && stables.is_empty() {
                        return Err("build at least one item".into());
                    }
                    if !rooms.is_empty() {
                        build_rooms_batch(p, rooms, 0)?;
                    }
                    for &i in stables {
                        build_stable(p, i)?
                    }
                } else {
                    return Err("build details required".into());
                }
            }
            Space::Fencing => match detail {
                Detail::Fence { pastures } => build_pastures(p, pastures, None)?,
                Detail::FenceDetailed {
                    pastures,
                    occupancy,
                } => build_pastures(p, pastures, Some(occupancy))?,
                _ => return Err("pasture details required".into()),
            },
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                // Round gate for ModestFamilyGrowth must be checked BEFORE any card play
                // (legacy semantics: gate error before paying costs)
                if space == Space::ModestFamilyGrowth && self.public.round < 5 {
                    return Err("modest family growth is only available from round 5".into());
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
                    crate::card_events::load_card_stacks_on_play(
                        &self.card_set,
                        id,
                        card_id,
                        &mut self.public.card_stacks,
                    )?;
                    // Post-play pass (C006/C007 `PostPlayPassLeft`): the same
                    // destination rule applies when the minor is played via
                    // family growth.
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
                } else if !matches!(detail, Detail::None) {
                    return Err("invalid growth details".into());
                }
            }
            Space::FamilyGrowthNoRoom => {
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
                    sow(&mut self.public.players[id], plantings)?;
                    if *bake > 0 {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    bake_bread(&mut self.public.players[id], *bake)?;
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
                    sow(&mut self.public.players[id], plantings)?;
                    if !baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    bake_allocated(&mut self.public.players[id], baking)?;
                    if sowed {
                        self.dispatch_after_sow(id)?;
                    }
                }
                Detail::SowCardField { field, good } => {
                    let p = &mut self.public.players[id];
                    apply_sow_card_field(p, *field, *good)?;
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
                        plow(p, *i)?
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
                    crate::card_events::load_card_stacks_on_play(
                        &self.card_set,
                        id,
                        card_id,
                        &mut self.public.card_stacks,
                    )?;
                    // Post-play pass (C006/C007 `PostPlayPassLeft`): pass the
                    // card to the left neighbor's hand after the play resolves.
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
                    crate::card_events::load_card_stacks_on_play(
                        &self.card_set,
                        id,
                        card_id,
                        &mut self.public.card_stacks,
                    )?;
                    // Apply the chosen on-play gain option (C007).
                    crate::cards::apply_choice_gain(
                        &mut self.public.players[id],
                        &choice_options,
                        *option,
                    )?;
                    // Post-play pass (C006/C007 `PostPlayPassLeft`).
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
                }
                Detail::Buy {
                    improvement,
                    instant_bake,
                } => {
                    if *instant_bake > 0 {
                        self.apply_before_bake_gains_for(id)?;
                    }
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
                }
                Detail::BuyDetailed {
                    improvement,
                    instant_baking,
                } => {
                    if !instant_baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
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
                }
                Detail::BuyWithMode {
                    improvement,
                    instant_baking,
                    mode,
                } => {
                    if !instant_baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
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
                        if *instant_bake > 0 {
                            self.apply_before_bake_gains_for(id)?;
                        }
                        let p = &mut self.public.players[id];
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
                        if !instant_baking.is_empty() {
                            self.apply_before_bake_gains_for(id)?;
                        }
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
                                mode: *purchase_mode,
                            },
                        )?;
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
                        build_pastures(p, pastures, None)?;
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
                        build_pastures(p, pastures, occupancy.as_deref())?;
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
        // Common space-goods foundation: any extra goods placed on this action
        // space (heterogeneous goods on accumulation spaces, or goods on
        // non-accumulation spaces like GrainUtilization) are taken by the visitor.
        let extra = self.public.take_all_extra_goods(space);
        for (good, amount) in extra {
            self.public.players[id].supply.gain(good, amount);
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
            FreeAction::CardExchange { card_id, option } => {
                use crate::cards::{AnytimeFrequency, CardEffect};
                if !p.played_cards.iter().any(|c| c == card_id) {
                    return Err(format!("card not in play: {card_id}"));
                }
                let card = self
                    .card_set
                    .definition(card_id)
                    .ok_or_else(|| format!("unknown card: {card_id}"))?;
                let (options, frequency) = card
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        CardEffect::AnytimeExchange { options, frequency } => {
                            Some((options.clone(), *frequency))
                        }
                        _ => None,
                    })
                    .ok_or_else(|| format!("card has no anytime exchange: {card_id}"))?;
                let opt = options.get(*option).ok_or_else(|| {
                    format!("invalid anytime exchange option {option} for {card_id}")
                })?;
                match frequency {
                    AnytimeFrequency::OncePerRound => {
                        if self.public.card_uses.get(card_id).copied().unwrap_or(0) >= 1 {
                            return Err(format!(
                                "anytime exchange already used this round: {card_id}"
                            ));
                        }
                    }
                    AnytimeFrequency::OncePerGame => {
                        if self
                            .public
                            .card_uses_game
                            .get(card_id)
                            .copied()
                            .unwrap_or(0)
                            >= 1
                        {
                            return Err(format!(
                                "anytime exchange already used this game: {card_id}"
                            ));
                        }
                    }
                    AnytimeFrequency::EachTime => {}
                }
                let round = self.public.round;
                if let Some(reserve) = &opt.reserve {
                    let reachable = reserve
                        .offsets
                        .iter()
                        .any(|&offset| u32::from(round) + u32::from(offset) <= 14);
                    if !reachable {
                        return Err(format!(
                            "anytime reserve has no reachable future round: {card_id}"
                        ));
                    }
                }
                let p = &mut self.public.players[id];
                for &(good, amount) in &opt.give {
                    p.supply.pay(good, amount)?;
                }
                for &animal in &opt.give_animals {
                    take_one_animal_from_farm(p, animal)?;
                }
                for &(good, amount) in &opt.receive {
                    p.supply.gain(good, amount);
                }
                if opt.points > 0 {
                    p.bonus_points = p
                        .bonus_points
                        .checked_add(i32::try_from(opt.points).map_err(|_| "points overflow")?)
                        .ok_or("bonus points overflow")?;
                }
                let defs = self.card_set.definitions.clone();
                for &animal in &opt.receive_animals {
                    let plan = crate::card_events::auto_animal_plan(p, animal, 1);
                    place_animals(p, &plan, 1, &defs)?;
                }
                if let Some(reserve) = &opt.reserve {
                    for &offset in &reserve.offsets {
                        let target = round.saturating_add(offset);
                        if target <= 14 {
                            p.schedule_round_space_delivery(
                                target,
                                card_id.as_str(),
                                crate::model::RoundSpacePayload::Good {
                                    good: reserve.good,
                                    amount: reserve.amount,
                                },
                            );
                        }
                    }
                }
                match frequency {
                    AnytimeFrequency::OncePerRound => {
                        *self.public.card_uses.entry(card_id.clone()).or_insert(0) += 1;
                    }
                    AnytimeFrequency::OncePerGame => {
                        *self
                            .public
                            .card_uses_game
                            .entry(card_id.clone())
                            .or_insert(0) += 1;
                    }
                    AnytimeFrequency::EachTime => {}
                }
            }
            FreeAction::TakeTopFromCardStack { card_id } => {
                if !p.played_cards.contains(card_id) {
                    return Err(format!("card {card_id} is not played by player {id}"));
                }
                let def = self
                    .card_set
                    .definition(card_id)
                    .ok_or_else(|| format!("unknown card {card_id}"))?;
                let (cost_good, cost_amount) = def
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        crate::cards::CardEffect::CardStackFreeTakeTop {
                            cost_good,
                            cost_amount,
                        } => Some((*cost_good, *cost_amount)),
                        _ => None,
                    })
                    .ok_or_else(|| {
                        format!("card {card_id} does not support TakeTopFromCardStack")
                    })?;
                let key = crate::card_stack::CardStackKey::new(id, card_id);
                let has_item = self
                    .public
                    .card_stacks
                    .get(&key)
                    .is_some_and(|s| !s.is_empty());
                if !has_item {
                    return Err(format!("card stack for {card_id} is empty"));
                }
                p.supply.pay(cost_good, cost_amount)?;
                let tok = self
                    .public
                    .card_stacks
                    .get_mut(&key)
                    .and_then(|s| s.pop().ok())
                    .ok_or_else(|| format!("card stack for {card_id} is empty"))?;
                if self
                    .public
                    .card_stacks
                    .get(&key)
                    .is_some_and(|s| s.is_empty())
                {
                    self.public.card_stacks.remove(&key);
                }
                crate::card_events::grant_card_stack_token(&self.card_set, p, &tok, 1)?;
            }
            FreeAction::BuyFromCardStack { card_id, token } => {
                if !p.played_cards.contains(card_id) {
                    return Err(format!("card {card_id} is not played by player {id}"));
                }
                let def = self
                    .card_set
                    .definition(card_id)
                    .ok_or_else(|| format!("unknown card {card_id}"))?;
                let (cost_good, cost_amount) = def
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        crate::cards::CardEffect::CardStackFreeBuyMultiset { prices } => {
                            prices.iter().find_map(|(tok, g, amt)| {
                                if tok == token {
                                    Some((*g, *amt))
                                } else {
                                    None
                                }
                            })
                        }
                        _ => None,
                    })
                    .ok_or_else(|| format!("card {card_id} has no purchase price for {token:?}"))?;
                let key = crate::card_stack::CardStackKey::new(id, card_id);
                let avail = self
                    .public
                    .card_stacks
                    .get(&key)
                    .map(|s| s.count(token))
                    .unwrap_or(0);
                if avail == 0 {
                    return Err(format!("card stack for {card_id} has no {token:?} left"));
                }
                p.supply.pay(cost_good, cost_amount)?;
                if let Some(stack) = self.public.card_stacks.get_mut(&key) {
                    stack.remove(token, 1)?;
                }
                if self
                    .public
                    .card_stacks
                    .get(&key)
                    .is_some_and(|s| s.is_empty())
                {
                    self.public.card_stacks.remove(&key);
                }
                crate::card_events::grant_card_stack_token(&self.card_set, p, token, 1)?;
            }
            FreeAction::DepositUniqueToCardStack { card_id, good } => {
                if !p.played_cards.contains(card_id) {
                    return Err(format!("card {card_id} is not played by player {id}"));
                }
                let def = self
                    .card_set
                    .definition(card_id)
                    .ok_or_else(|| format!("unknown card {card_id}"))?;
                let (allowed_goods, gain_good, gain_amount) = def
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        crate::cards::CardEffect::CardStackFreeDepositUniqueForGain {
                            allowed_goods,
                            gain_good,
                            gain_amount,
                        } => Some((allowed_goods, *gain_good, *gain_amount)),
                        _ => None,
                    })
                    .ok_or_else(|| {
                        format!("card {card_id} does not support DepositUniqueToCardStack")
                    })?;
                if !allowed_goods.contains(good) {
                    return Err(format!("good {good:?} is not allowed on {card_id}"));
                }
                let tok = crate::card_stack::CardStackToken::Good(*good);
                let key = crate::card_stack::CardStackKey::new(id, card_id);
                if self
                    .public
                    .card_stacks
                    .get(&key)
                    .is_some_and(|s| s.contains(&tok))
                {
                    return Err(format!("good {good:?} was already placed on {card_id}"));
                }
                p.supply.pay(*good, 1)?;
                let stack = self.public.card_stacks.entry(key).or_insert_with(|| {
                    crate::card_stack::CardStack::new(crate::card_stack::CardStackMode::Multiset)
                });
                stack.add(tok, 1)?;
                p.supply.gain(gain_good, gain_amount);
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
/// First grid cell where `plow` would succeed (engine plow legality:
/// empty tile, not a stable, adjacency when the grid already has fields),
/// or `None` when the player cannot legally plow anywhere.
pub(crate) fn first_legal_plow_cell(p: &Player) -> Option<usize> {
    (0..FARM_CELLS).find(|&i| {
        matches!(p.farm[i].tile, Tile::Empty)
            && !p.farm[i].stable
            && !crate::cards::future_site_locked(p, i)
            && (p.grid_fields() == 0
                || neighbors(i)
                    .iter()
                    .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. })))
    })
}
pub(crate) fn plow(p: &mut Player, i: usize) -> Result<()> {
    plow_at(p, i, true)
}

/// Place one field tile on cell `i`. `adjacent` keeps the Farmland
/// action's adjacency rule (a new field must touch an existing one once the
/// player has any); `false` allows a detached field, which C017 新しい畑
/// (Newly-Plowed Field) prints ("it need not be adjacent to another field").
pub(crate) fn plow_at(p: &mut Player, i: usize, adjacent: bool) -> Result<()> {
    if i >= FARM_CELLS || !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return Err("field needs empty tile".into());
    }
    if adjacent
        && p.grid_fields() > 0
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
    let mut placed = 0;
    for _ in 0..fields {
        let Some(cell) = (0..FARM_CELLS).find(|&i| {
            matches!(p.farm[i].tile, Tile::Empty)
                && !p.farm[i].stable
                && (!adjacent
                    || p.grid_fields() == 0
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

pub(crate) fn renovate_for_effect(p: &mut Player) -> Result<()> {
    construction::renovate(p)
}

/// Exchange one major improvement owned by `player` (`from`) for another
/// currently available in `improvement_market` (`to`), without paying any
/// resource cost and without firing `ImprovementPlayed` (e.g. D027 再教育).
pub fn exchange_major_improvement(
    player: &mut Player,
    improvement_market: &mut Vec<Improvement>,
    from: Improvement,
    to: Improvement,
) -> Result<()> {
    if from == to {
        return Err("cannot exchange an improvement for itself".into());
    }
    let Some(owned_pos) = player.improvements.iter().position(|&imp| imp == from) else {
        return Err(format!("player does not own {:?}", from));
    };
    if player.improvements.contains(&to) {
        return Err(format!("player already owns {:?}", to));
    }
    let Some(market_pos) = improvement_market.iter().position(|&imp| imp == to) else {
        return Err(format!("{:?} is not available in improvement market", to));
    };
    let returned = player.improvements.remove(owned_pos);
    let gained = improvement_market.remove(market_pos);
    improvement_market.push(returned);
    player.improvements.push(gained);
    Ok(())
}

pub(crate) fn grow(p: &mut Player, room_only: bool) -> Result<()> {
    if p.family >= 5
        || room_only
            && p.rooms() + usize::from(p.extra_housing) + usize::from(p.homekeeper_extra_capacity())
                <= p.family as usize
    {
        return Err("family growth not permitted".into());
    }
    p.family += 1;
    p.newborns += 1;
    Ok(())
}
pub fn sow(p: &mut Player, assignments: &[Plant]) -> Result<()> {
    let mut visited = BTreeSet::new();
    for a in assignments {
        if a.cell >= FARM_CELLS || !visited.insert(a.cell) {
            return Err("invalid empty field".into());
        }
        // B072 農業愛: sow onto a fenced 1–2 space pasture. The sown pasture
        // also counts as a field and houses one animal fewer per farm space
        // (Player::pasture_capacity); the field phase then removes 1 crop per
        // harvest like any other field.
        if !matches!(p.farm[a.cell].tile, Tile::Field { .. }) {
            sow_pasture_with_b072(p, a)?;
            continue;
        }
        if !matches!(
            p.farm[a.cell].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ) {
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

/// Sow one good onto a card field through the sow action (Detail::SowCardField).
/// Pays the good from supply (wood/stone pay Good::Wood/Good::Stone); the
/// initial stack is SowableGood::initial_stack() × CardField::multiplier.
/// Grid sow-event dispatch is deliberately not fired: card-field sowing is
/// not a grid Plant action (E050-style after-sow triggers read grid sows).
pub(crate) fn apply_sow_card_field(p: &mut Player, field: usize, good: SowableGood) -> Result<()> {
    let f = p.card_fields.get_mut(field).ok_or("no such card field")?;
    if !f.can_sow(good) || f.sown.is_some() {
        return Err("good cannot be sown on this card field".into());
    }
    p.supply.pay(good.to_good(), 1)?;
    f.sow(good).map_err(|e| format!("card field sow: {e}"))?;
    Ok(())
}

/// B072 農業愛: sow one crop onto a fenced 1–2 space pasture. Requires B072
/// played; a 3+-space pasture is denied and a pasture can carry at most one
/// sown crop. The crop is stored as a card field linked to the pasture, so
/// scoring (`fields`, `total_crop`) and the field-phase decrement all share
/// the card-field model.
fn sow_pasture_with_b072(p: &mut Player, a: &Plant) -> Result<()> {
    if !p.played_cards.iter().any(|id| id == "B072") {
        return Err("invalid empty field".into());
    }
    let pasture = p
        .pastures
        .iter()
        .find(|pasture| pasture.cells.contains(&a.cell))
        .ok_or("invalid empty field")?;
    if pasture.cells.len() > 2 {
        return Err("B072 sows only on 1-2 space pastures".into());
    }
    let pasture_id = pasture.id;
    if p.card_fields
        .iter()
        .any(|f| f.pasture_id == Some(pasture_id))
    {
        return Err("pasture already sown".into());
    }
    let good = match a.crop {
        Crop::Grain => Good::Grain,
        Crop::Vegetable => Good::Vegetable,
    };
    p.supply.pay(good, 1)?;
    let mut field = CardField::new(format!("B072-pasture-{pasture_id}"), "B072")
        .with_allowed_goods(vec![SowableGood::Grain, SowableGood::Vegetable])
        .with_multiplier(1)
        .with_counts_as_field(true)
        .with_pasture_id(pasture_id);
    field
        .sow(SowableGood::from_crop(a.crop))
        .map_err(|e| format!("B072 pasture sow: {e}"))?;
    p.card_fields.push(field);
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
