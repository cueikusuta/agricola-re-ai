//! Harvest operations, with external decisions specified in a replayable plan.
//! Official order: field phase, feeding phase, breeding phase.
use crate::breeding::BreedingPlan;
use crate::cards::{
    CardDefinition, CardEffect, HarvestExchangeCap, HarvestExchangeCondition,
    HarvestExchangeOption, HarvestExchangePhase,
};
use crate::engine::Result;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedSource {
    StoredFood,
    Joinery,
    Pottery,
    Basketry,
    Vegetables,
    Grain,
    Sheep,
    Boar,
    Cattle,
}

impl FeedSource {
    pub const ALL: [Self; 9] = [
        Self::StoredFood,
        Self::Joinery,
        Self::Pottery,
        Self::Basketry,
        Self::Vegetables,
        Self::Grain,
        Self::Sheep,
        Self::Boar,
        Self::Cattle,
    ];
}

/// A decision artifact from the policy: which resources to use first and
/// whether to defer eating livestock breeding pairs until other resources
/// have been considered. The rule engine validates and executes the plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedingPlan {
    pub priorities: Vec<FeedSource>,
    pub preserve_pairs_first: bool,
    /// Voluntary use of workshop processing, even if the family is already fed.
    #[serde(default)]
    pub extra_crafting: Vec<Improvement>,
    /// C066 永遠のライ麦畑: at grain >= 3 the owner may take 1 grain INSTEAD
    /// of the 1 food. `true` opts back into the food. Default `false`
    /// (= take the grain), matching spec test C066-three and the card text
    /// 「3以上ある場合は代わりに小麦1を得る」. PR #385 review finding (b).
    #[serde(default)]
    pub c066_take_food_instead: bool,
    /// A118 樹木庭師: how many times to run the printed "pay 1 food, gain
    /// 1 wood" exchange during the harvest field phase. Capped at 2 by
    /// validation (「1つにつき食料1で購入…木材2まで」). Executed plan-driven by
    /// `harvest_fields`; the dispatcher scan stays dormant. Default 0.
    /// PR #385 review finding (c).
    #[serde(default)]
    pub a118_wood_buys: u32,
    /// A062 樽詰ビール (Beer Keg): during the feeding phase of each harvest
    /// the owner may exchange `a062_grain` grain (1..=3) for exactly 3 food
    /// and `grain - 1` bonus points. 0 declines. Validated: <= 3.
    #[serde(default)]
    pub a062_grain: u32,
    /// C055 アトリエ (Studio): during the feeding phase of each harvest the
    /// owner may run exactly one conversion: wood/clay -> 2 food, stone ->
    /// 3 food. None declines.
    #[serde(default)]
    pub c055_convert: Option<Good>,
    /// C059 シュナップス蒸留所 (Schnapps Distillery): during the feeding
    /// phase of each harvest the owner may cook 1 vegetable into 5 food.
    #[serde(default)]
    pub c059_cook: bool,
    /// C063 クラフトビール醸造所 (Craft Brewery): during the feeding phase
    /// of each harvest the owner may brew: 1 grain from supply AND 1 grain
    /// taken from a standing grain field (taken by `c063_field_taken` at the
    /// start of the field phase) -> 4 food and 2 points.
    #[serde(default)]
    pub c063_brew: bool,
    /// D062 ビールタップ (Beer Tap): during the feeding phase of each
    /// harvest the owner may exchange exactly 2/3/4 grain for 3/6/9 food
    /// (one shared choice per harvest). 0 declines. Validated: 0/2/3/4.
    #[serde(default)]
    pub d062_grain: u32,
    /// D084 飼料ペレット (Feed Pellets): during the feeding phase of each
    /// harvest the owner may convert 1 vegetable into 1 animal of a type
    /// already owned (placed into an existing pasture/stable with room).
    /// None declines.
    #[serde(default)]
    pub d084_animal: Option<Animal>,
    /// Generic plan-driven choices for `CardEffect::SpendResource` cards at
    /// harvest triggers (`HarvestStart`, `HarvestFieldPhase`, `HarvestFeeding`):
    /// maps `card_id -> chosen option index`. Omitted entries decline.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spend_choices: BTreeMap<String, usize>,
    /// Generic plan-driven harvest exchanges (`CardEffect::HarvestExchange`)
    /// executed at each card's declared `HarvestExchangePhase`.
    /// Omitted from serialization when empty so legacy saves and `state_hash`
    /// remain byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harvest_exchanges: Vec<HarvestExchangeChoice>,
}

/// One planned invocation of a `CardEffect::HarvestExchange` card during a harvest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestExchangeChoice {
    pub card_id: String,
    #[serde(default)]
    pub option_index: usize,
    #[serde(default = "default_exchange_times")]
    pub times: u32,
}

fn default_exchange_times() -> u32 {
    1
}
impl Default for FeedingPlan {
    fn default() -> Self {
        Self {
            priorities: FeedSource::ALL.to_vec(),
            preserve_pairs_first: true,
            extra_crafting: vec![],
            c066_take_food_instead: false,
            a118_wood_buys: 0,
            a062_grain: 0,
            c055_convert: None,
            c059_cook: false,
            c063_brew: false,
            d062_grain: 0,
            d084_animal: None,
            spend_choices: BTreeMap::new(),
            harvest_exchanges: vec![],
        }
    }
}
impl FeedingPlan {
    pub fn validate(&self) -> Result<()> {
        let distinct: BTreeSet<_> = self.priorities.iter().copied().collect();
        if self.priorities.len() != FeedSource::ALL.len()
            || distinct != FeedSource::ALL.into_iter().collect()
        {
            return Err("feeding order must contain each source once".into());
        }
        let chosen: BTreeSet<_> = self.extra_crafting.iter().copied().collect();
        if chosen.len() != self.extra_crafting.len()
            || self.extra_crafting.iter().any(|card| {
                !matches!(
                    card,
                    Improvement::Joinery | Improvement::Pottery | Improvement::Basketry
                )
            })
        {
            return Err("extra crafting must list each owned workshop at most once".into());
        }
        if self.a118_wood_buys > A118_MAX_WOOD_BUYS {
            return Err("a118 wood buys exceed the printed cap of 2".into());
        }
        if self.a062_grain > 3 {
            return Err("a062 grain exchange must be 0..=3".into());
        }
        if !matches!(self.d062_grain, 0 | 2 | 3 | 4) {
            return Err("d062 grain exchange must be 0, 2, 3 or 4".into());
        }
        if let Some(good) = self.c055_convert {
            if !matches!(good, Good::Wood | Good::Clay | Good::Stone) {
                return Err("c055 conversion must be wood, clay or stone".into());
            }
        }
        for choice in &self.harvest_exchanges {
            if choice.times > 16 {
                return Err("harvest exchange times exceed safety cap".into());
            }
        }
        Ok(())
    }
}

/// A118 樹木庭師 printed exchange cap: 「追加で木材2まで」.
pub const A118_MAX_WOOD_BUYS: u32 = 2;

/// The policy sees only a public observation after field crops are harvested;
/// the engine logs all resulting plans for deterministic action-only replay.
pub trait HarvestDetailPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan;
    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        BreedingPlan::simple(&obs.public.players[obs.player_id])
    }
}
pub struct SimpleHarvestDetails;
impl HarvestDetailPolicy for SimpleHarvestDetails {
    fn plan_feeding(&self, _: &Observation) -> FeedingPlan {
        FeedingPlan::default()
    }
}

impl Game {
    /// Only an internal preview copy is used to query policies at the
    /// beginning of the harvest. The real field phase happens in harvest().
    /// Execute one player's crop harvest immediately (C072 収穫祭計画).
    pub(crate) fn yield_fields_now(p: &mut Player) -> Result<()> {
        for cell in &mut p.farm {
            if let Tile::Field {
                crop: Some(kind),
                remaining,
            } = &mut cell.tile
            {
                if *remaining > 0 {
                    let good = if *kind == Crop::Grain {
                        Good::Grain
                    } else {
                        Good::Vegetable
                    };
                    p.supply.gain(good, 1);
                    *remaining -= 1;
                    if *remaining == 0 {
                        cell.tile = Tile::Field {
                            crop: None,
                            remaining: 0,
                        };
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn harvest_fields(&mut self) -> Result<()> {
        // Cardless games have no harvest effects at all, so skip the dispatch
        // entirely: this is the hot path for the cardless baseline.
        let carded = self.card_set.enabled();
        // The field phase is one effect chain across all players, so the budget
        // is reset once here rather than per player.
        if carded {
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        }
        // Capture the D032 snapshot (goods standing in fields) at the start of
        // the final-harvest field phase, BEFORE any field's `remaining` is
        // decremented. The spec counts goods that stood before the final
        // harvest, not what remains after each field yields one good.
        if self.public.round == 14 {
            for player in &mut self.public.players {
                let goods: u32 = player
                    .farm
                    .iter()
                    .map(|cell| match cell.tile {
                        Tile::Field {
                            crop: Some(_),
                            remaining,
                        } => remaining as u32,
                        _ => 0,
                    })
                    .sum();
                player.field_goods_before_final_harvest = Some(goods);
            }
        }
        for p in 0..self.public.players.len() {
            // Route the harvest trigger through the dispatcher so the event
            // budget and per-card use limits apply.
            if carded {
                crate::card_events::dispatch_harvest_field_with_accumulations(
                    &self.card_set,
                    p,
                    &mut self.cards,
                    &mut self.public.players,
                    &mut self.public.card_accumulations,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    self.public.round,
                    &self.public.used,
                    // Current public accumulations, read-only: A104 木材収穫者
                    // counts the wood accumulation spaces at the field phase.
                    // The map is not consumed or mutated here.
                    &self.public.accumulations,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                    &mut self.pending,
                )?;
            }
            let p_idx = p;
            let mut harvested_fields = 0u32;
            {
                let p = &mut self.public.players[p_idx];
                for cell in &mut p.farm {
                    if let Tile::Field {
                        crop: Some(kind),
                        remaining,
                    } = &mut cell.tile
                    {
                        if *remaining > 0 {
                            let good = if *kind == Crop::Grain {
                                Good::Grain
                            } else {
                                Good::Vegetable
                            };
                            p.supply.gain(good, 1);
                            *remaining -= 1;
                            harvested_fields += 1;
                            if *remaining == 0 {
                                cell.tile = Tile::Field {
                                    crop: None,
                                    remaining: 0,
                                };
                            }
                        }
                    }
                }
                // C006 石取り作業 / Stone Clearing (BGA spec
                // `harvest_at: "next_field_phase"`): stones placed on fields are
                // collected by the owner at the field phase and the per-field
                // counter is reset. Single source of truth shared with the legacy
                // `cards::harvest_field_rewards` via
                // [`crate::cards::harvest_field_stones`].
                crate::cards::harvest_field_stones(&self.card_set, p)?;
            }
            if carded && harvested_fields > 0 {
                crate::card_events::dispatch_harvest_field_card_stacks(
                    &self.card_set,
                    p_idx,
                    harvested_fields,
                    &mut self.public.players,
                    &mut self.public.card_stacks,
                )?;
            }
            let p = &mut self.public.players[p_idx];
            // Harvest card fields (processed after the grid fields): exactly
            // 1 unit per card field per field phase. Wood/stone return as
            // Good::Wood/Good::Stone and never enter crop scoring; grain and
            // vegetable card fields stay inside Player::total_crop.
            for index in 0..p.card_fields.len() {
                let Some((sown, was_last)) = p.card_fields[index].harvest() else {
                    continue;
                };
                p.supply.gain(sown.to_good(), 1);
                // E072 アーティチョーク畑: +1 food for a field phase in which at
                // least 1 good was harvested from this card field. Each card
                // field harvests exactly 1 per field phase, so at most 1 food;
                // a fallow field harvests nothing and grants 0.
                if p.card_fields[index].on_any_harvest == Some(CardFieldHook::GainFoodOnAnyHarvest)
                {
                    p.supply.gain(Good::Food, 1);
                }
                if !was_last {
                    continue;
                }
                // Last-unit hooks fire only when THIS harvest emptied the field.
                match p.card_fields[index].on_last_harvest {
                    Some(CardFieldHook::GainVegetableOnLastWood) => {
                        // E068: gain 1 vegetable when the last wood is harvested.
                        p.supply.gain(Good::Vegetable, 1);
                    }
                    Some(CardFieldHook::PlowFieldOnLastVegetable) => {
                        // E069: the player MAY plow 1 field. Legality matches
                        // the engine `plow` action exactly (empty tile, not a
                        // stable, adjacency when the grid already has fields).
                        // Optional decision: with no legal cell the player
                        // declines and nothing happens (never a hard error).
                        if let Some(i) = crate::engine::first_legal_plow_cell(p) {
                            crate::engine::plow(p, i)?;
                        }
                    }
                    Some(CardFieldHook::RotateCropOnLastHarvest) => {
                        // E070 輪作畑: when the last grain/vegetable is removed,
                        // the opposite crop is acquired and immediately sown on
                        // this same card field. The rotate sow never re-fires
                        // the hook: sowing is not a harvest.
                        let rotate_to = match sown {
                            SowableGood::Grain => SowableGood::Vegetable,
                            SowableGood::Vegetable => SowableGood::Grain,
                            other => other,
                        };
                        if let Some(field) = p.card_fields.get_mut(index) {
                            let _ = field.sow(rotate_to);
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
    /// Called only on the preview AFTER field harvesting, to generate
    /// breeding decisions from the actual post-feeding public state.
    pub(crate) fn feed_after_fields(&mut self, plans: &[FeedingPlan]) -> Result<()> {
        if plans.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        for (player, plan) in self.public.players.iter_mut().zip(plans) {
            feed(player, plan)?;
        }
        Ok(())
    }

    pub(crate) fn harvest(
        &mut self,
        feeding: &[FeedingPlan],
        breeding: &[BreedingPlan],
    ) -> Result<()> {
        if !HARVEST_ROUNDS.contains(&self.public.round) {
            return Err("harvest in non-harvest round".into());
        }
        if breeding.len() != self.public.players.len() {
            return Err("breeding plan per player required".into());
        }
        // Harvest-start one-shot `grant_action` effects (e.g. C024 小麦畑のベッド):
        // fire at the first harvest after playing the card, consume the one-shot
        // marker regardless of whether the condition (e.g. free room) was met so
        // later harvests do not re-trigger, and apply the granted action.
        if self.card_set.enabled() {
            let num_players = self.public.players.len();
            for id in 0..num_players {
                let played = self.public.players[id].played_cards.clone();
                for cid in played {
                    let grants: Vec<crate::model::OnPlayGrant> = self
                        .card_set
                        .definition(&cid)
                        .map(|def| {
                            def.effects
                                .iter()
                                .filter_map(|e| match e {
                                    crate::cards::CardEffect::HarvestStartOnceGrantAction {
                                        grant,
                                    } => Some(*grant),
                                    _ => None,
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if grants.is_empty() {
                        continue;
                    }
                    let use_key = format!("harvest_once:{id}:{cid}");
                    if self
                        .public
                        .card_uses_game
                        .get(&use_key)
                        .copied()
                        .unwrap_or(0)
                        > 0
                    {
                        continue;
                    }
                    self.public.card_uses_game.insert(use_key, 1);
                    for grant in grants {
                        if let crate::model::OnPlayGrant::FamilyGrowth { requires_room } = grant {
                            let _ =
                                crate::engine::grow(&mut self.public.players[id], requires_room);
                        }
                    }
                }
            }
        }
        // C063 クラフトビール醸造所: the brewery takes 1 grain from a
        // standing grain field at the start of the field phase, before the
        // fields yield. Recorded per player so the feeding step knows the
        // field grain was secured (the supply half is settled there).
        // For indivisible exchange: if supply grain is unavailable at feeding
        // time, the field grain is restored (spec: both or neither).
        // Reusable harvest-start SpendResource cards (e.g. A166 Haydryer) run
        // immediately before the harvest begins (before field phase).
        if self.card_set.enabled() {
            execute_harvest_spend_resources(
                &mut self.public.players,
                feeding,
                &self.card_set,
                crate::cards::SpendResourceTrigger::HarvestStart,
            )?;
        }
        let mut c063_field_cell = vec![None; self.public.players.len()];
        if self.card_set.enabled() {
            for (id, plan) in feeding.iter().enumerate() {
                if !plan.c063_brew {
                    continue;
                }
                let owns_c063 = self.public.players[id]
                    .played_cards
                    .iter()
                    .any(|c| c == "C063");
                if !owns_c063 {
                    continue;
                }
                let mut found_cell = None;
                for (cell_idx, cell) in self.public.players[id].farm.iter_mut().enumerate() {
                    if let Tile::Field {
                        crop: Some(Crop::Grain),
                        mut remaining,
                    } = cell.tile
                    {
                        if remaining > 0 {
                            remaining -= 1;
                            cell.tile = if remaining == 0 {
                                Tile::Field {
                                    crop: None,
                                    remaining: 0,
                                }
                            } else {
                                Tile::Field {
                                    crop: Some(Crop::Grain),
                                    remaining,
                                }
                            };
                            found_cell = Some(cell_idx);
                            break;
                        }
                    }
                }
                let Some(cell_idx) = found_cell else { continue };
                c063_field_cell[id] = Some(cell_idx);
            }
        }
        // Snapshot how many vegetable fields will yield in this field phase
        // (1 vegetable per growing vegetable field) so A059 じゃがいも畝立て機
        // knows whether at least 1 vegetable was harvested this harvest.
        let vegetables_harvested: Vec<u32> = self
            .public
            .players
            .iter()
            .map(|player| {
                player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(
                            cell.tile,
                            Tile::Field {
                                crop: Some(Crop::Vegetable),
                                remaining
                            } if remaining > 0
                        )
                    })
                    .count() as u32
            })
            .collect();
        let mut exchange_uses: Vec<std::collections::HashMap<String, u32>> =
            vec![std::collections::HashMap::new(); self.public.players.len()];
        self.harvest_fields()?;
        // Reusable harvest-field-phase SpendResource cards (e.g. C098 Cube Cutter).
        if self.card_set.enabled() {
            execute_harvest_spend_resources(
                &mut self.public.players,
                feeding,
                &self.card_set,
                crate::cards::SpendResourceTrigger::HarvestFieldPhase,
            )?;
        }
        // A118 樹木庭師: plan-driven optional exchanges, run after the field
        // dispatcher granted the printed fixed wood. The plan count is
        // validated (<= 2) and bounded by the food actually available.
        for (id, plan) in feeding.iter().enumerate() {
            for _ in 0..plan.a118_wood_buys {
                let p = &mut self.public.players[id];
                let owns_a118 = p.played_cards.iter().any(|c| c == "A118");
                if !owns_a118 {
                    return Err("a118 wood buys require the printed card".into());
                }
                if p.supply.food < 1 {
                    return Err("a118 wood buys exceed the available food".into());
                }
                p.supply.food -= 1;
                p.supply.gain(Good::Wood, 1);
            }
        }
        // After-field-phase harvest exchanges (A059 optional/mandatory, A061,
        // C029, C098, C110): run after crops enter supply and before feeding
        // so produced food can cover the feeding cost.
        if self.card_set.enabled() {
            execute_harvest_exchanges(
                HarvestExchangePhase::AfterFieldPhase,
                &mut self.public.players,
                feeding,
                &self.card_set.definitions,
                &vegetables_harvested,
                &mut exchange_uses,
            )?;
        }
        // Feeding-phase exchanges: automatic gains (D012, E048) and the
        // owner-chosen exchanges (legacy A062/C055/C059/C063/D062/D084 plus
        // generic HarvestExchange cards such as C049/C105/D108/D155/E039).
        // Runs before feeding so converted food can cover the feeding cost.
        execute_harvest_feeding_exchanges(
            &mut self.public.players,
            feeding,
            &c063_field_cell,
            &self.card_set.definitions,
        )?;
        // Reusable harvest-feeding SpendResource cards (e.g. D108 Stone Carver),
        // executed before feeding so converted food can feed the family.
        if self.card_set.enabled() {
            execute_harvest_spend_resources(
                &mut self.public.players,
                feeding,
                &self.card_set,
                crate::cards::SpendResourceTrigger::HarvestFeeding,
            )?;
        }
        if self.card_set.enabled() {
            execute_harvest_exchanges(
                HarvestExchangePhase::Feeding,
                &mut self.public.players,
                feeding,
                &self.card_set.definitions,
                &vegetables_harvested,
                &mut exchange_uses,
            )?;
        }
        self.feed_after_fields(feeding)?;
        // After-feeding harvest exchanges (C041 Farm Store): run immediately
        // after family feeding settles and before breeding.
        if self.card_set.enabled() {
            execute_harvest_exchanges(
                HarvestExchangePhase::AfterFeeding,
                &mut self.public.players,
                feeding,
                &self.card_set.definitions,
                &vegetables_harvested,
                &mut exchange_uses,
            )?;
        }
        for (player, plan) in self.public.players.iter_mut().zip(breeding) {
            plan.apply(player)?;
        }
        // A153/B154: breeding births are animal acquisitions too — the spec
        // trigger `after_animal_acquisition` evaluates after every birth
        // route as well as on the market / card-granted routes.
        if self.card_set.enabled() {
            for p in 0..self.public.players.len() {
                crate::card_events::award_animal_acquisition_bonuses(
                    &self.card_set,
                    &mut self.public.players[p],
                )?;
            }
        }
        // Field phase -> feeding -> breeding are done: fire the "end of each
        // harvest" cards (A145 reed, C066 rye bonus). New tail dispatch added
        // by the PR #385 review-fix round (review finding (a)).
        if self.card_set.enabled() {
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
            for p in 0..self.public.players.len() {
                let take_food_instead = feeding
                    .get(p)
                    .map(|plan| plan.c066_take_food_instead)
                    .unwrap_or(false);
                crate::card_events::dispatch_after_harvest_complete_with_accumulations(
                    &self.card_set,
                    p,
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
                    take_food_instead,
                )?;
            }
            // Immediately after harvest completes (C034 Elephantgrass Plant).
            execute_harvest_exchanges(
                HarvestExchangePhase::AfterHarvest,
                &mut self.public.players,
                feeding,
                &self.card_set.definitions,
                &vegetables_harvested,
                &mut exchange_uses,
            )?;
        }
        // After the breeding phase, a shrinking space has already returned its
        // surplus animals (feed/breeding can spend grain), and B011 畝 pays
        // one food per unused spot on its card.
        let definitions = self.card_set.definitions.clone();
        for player in &mut self.public.players {
            crate::card_animal_hold::enforce_capacity(player, &definitions);
            let food = crate::card_animal_hold::post_breeding_food(player, &definitions);
            if food > 0 {
                player.supply.gain(Good::Food, food);
            }
        }
        Ok(())
    }
}
fn use_food(p: &mut Player, owed: &mut u32, created: u32) {
    let spent = created.min(*owed);
    *owed -= spent;
    p.supply.food += created - spent;
}
fn animal_food(p: &Player, animal: Animal) -> Option<u32> {
    if p.improvements
        .iter()
        .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
    {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 3,
            Animal::Cattle => 4,
        })
    } else if p
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
    {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 2,
            Animal::Cattle => 3,
        })
    } else {
        None
    }
}
fn feed_animals(p: &mut Player, owed: &mut u32, species: Animal, preserve_pair: bool) {
    if *owed == 0 {
        return;
    }
    let food = match animal_food(p, species) {
        Some(v) => v,
        None => return,
    };
    let mut removable = p
        .animal_count(species)
        .saturating_sub(if preserve_pair { 2 } else { 0 });
    for holding in &mut p.card_animal_holdings {
        if *owed == 0 || removable == 0 {
            break;
        }
        while *owed > 0 && removable > 0 {
            let Some(position) = holding.animals.iter().position(|a| *a == species) else {
                break;
            };
            holding.animals.remove(position);
            removable -= 1;
            let spent = (*owed).min(food);
            *owed -= spent;
            p.supply.food += food - spent;
        }
    }
    for pasture in &mut p.pastures {
        if *owed == 0 || removable == 0 {
            break;
        }
        if pasture.animal == Some(species) {
            while *owed > 0 && removable > 0 && pasture.quantity > 0 {
                pasture.quantity -= 1;
                removable -= 1;
                let spent = (*owed).min(food);
                *owed -= spent;
                p.supply.food += food - spent;
            }
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
        }
    }
    if *owed > 0 && removable > 0 && p.pet == Some(species) {
        p.pet = None;
        removable -= 1;
        use_food(p, owed, food);
    }
    for stable in &mut p.farm {
        if *owed == 0 || removable == 0 {
            break;
        }
        if stable.stable_animal == Some(species) {
            stable.stable_animal = None;
            removable -= 1;
            let spent = (*owed).min(food);
            *owed -= spent;
            p.supply.food += food - spent;
        }
    }
}
fn feed(p: &mut Player, plan: &FeedingPlan) -> Result<()> {
    plan.validate()?;
    let mut owed = (p.family - p.newborns) as u32 * 2 + p.newborns as u32;
    let mut used_workshops = BTreeSet::new();
    for source in &plan.priorities {
        if owed == 0 {
            break;
        }
        match source {
            FeedSource::StoredFood => {
                let n = owed.min(p.supply.food);
                owed -= n;
                p.supply.food -= n;
            }
            FeedSource::Joinery | FeedSource::Pottery | FeedSource::Basketry => {
                let (card, good, yield_food) = match source {
                    FeedSource::Joinery => (Improvement::Joinery, Good::Wood, 2),
                    FeedSource::Pottery => (Improvement::Pottery, Good::Clay, 2),
                    _ => (Improvement::Basketry, Good::Reed, 3),
                };
                if p.improvements.contains(&card) && p.supply.get(good) > 0 {
                    p.supply.pay(good, 1)?;
                    use_food(p, &mut owed, yield_food);
                    used_workshops.insert(card);
                }
            }
            FeedSource::Vegetables => {
                let value = if p
                    .improvements
                    .iter()
                    .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
                {
                    3
                } else if p
                    .improvements
                    .iter()
                    .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
                {
                    2
                } else {
                    1
                };
                while owed > 0 && p.supply.vegetable > 0 {
                    p.supply.vegetable -= 1;
                    use_food(p, &mut owed, value);
                }
            }
            FeedSource::Grain => {
                while owed > 0 && p.supply.grain > 0 {
                    p.supply.grain -= 1;
                    owed -= 1;
                }
            }
            FeedSource::Sheep => {
                feed_animals(p, &mut owed, Animal::Sheep, plan.preserve_pairs_first)
            }
            FeedSource::Boar => feed_animals(p, &mut owed, Animal::Boar, plan.preserve_pairs_first),
            FeedSource::Cattle => {
                feed_animals(p, &mut owed, Animal::Cattle, plan.preserve_pairs_first)
            }
        }
    }
    if owed > 0 && plan.preserve_pairs_first {
        // Do not take begging markers while edible livestock still exists.
        for source in &plan.priorities {
            match source {
                FeedSource::Sheep => feed_animals(p, &mut owed, Animal::Sheep, false),
                FeedSource::Boar => feed_animals(p, &mut owed, Animal::Boar, false),
                FeedSource::Cattle => feed_animals(p, &mut owed, Animal::Cattle, false),
                _ => (),
            }
        }
    }
    // A workshop may process one resource per harvest whether or not the
    // family still needs feeding. It may not process a second time.
    // The feeding phase is complete for this player: cards whose capacity
    // counts completed feeding phases (A148, B086) grow by one.
    p.feeding_phases_completed += 1;
    for card in &plan.extra_crafting {
        if used_workshops.contains(card) || !p.improvements.contains(card) {
            return Err("craft workshop not owned or already used this harvest".into());
        }
        let (good, produced) = match card {
            Improvement::Joinery => (Good::Wood, 2),
            Improvement::Pottery => (Good::Clay, 2),
            Improvement::Basketry => (Good::Reed, 3),
            _ => return Err("invalid craft workshop".into()),
        };
        p.supply.pay(good, 1)?;
        use_food(p, &mut owed, produced);
        used_workshops.insert(*card);
    }
    p.begging += owed;
    Ok(())
}

/// Resolve the feeding-phase effects granted during this harvest: automatic
/// gains (D012) and the owner-chosen exchanges (A062, C055, C059, C063,
/// D062, D084). Called from [`Game::harvest`] before [`feed`] so converted
/// food can cover the feeding cost.
///
/// Every choice is plan-driven and best-effort: a choice for a card the
/// player does not own, or that the player cannot afford, resolves to
/// nothing (spec tests A062-not-enough / D062-not-enough). `c063_field_cell`
/// is produced by the start-of-field-phase pass in [`Game::harvest`], which
/// secures 1 grain from a standing grain field before the fields yield.
/// For C063 indivisible exchange: if supply grain is unavailable, the field
/// grain is restored using the stored cell index on the current player.
fn execute_harvest_feeding_exchanges(
    players: &mut [Player],
    plans: &[FeedingPlan],
    c063_field_cell: &[Option<usize>],
    card_definitions: &[CardDefinition],
) -> Result<()> {
    // Build a map from card_id to its effects for quick lookup.
    let card_effects: std::collections::HashMap<&str, &Vec<CardEffect>> = card_definitions
        .iter()
        .map(|c| (c.id.as_str(), &c.effects))
        .collect();

    for (id, (player, plan)) in players.iter_mut().zip(plans.iter()).enumerate() {
        let owns =
            |card_id: &str, played_cards: &[String]| played_cards.iter().any(|c| c == card_id);
        // Collect automatic harvest feeding gains (D012 food) first
        // to avoid borrowing player while mutating it.
        let mut auto_gains = Vec::new();
        for cid in &player.played_cards {
            if let Some(effects) = card_effects.get(cid.as_str()) {
                for effect in effects.iter() {
                    match effect {
                        CardEffect::HarvestFeedingGain { good, amount } => {
                            auto_gains.push((*good, *amount));
                        }
                        CardEffect::HarvestFeedingGainByHouse {
                            good,
                            wood_amount,
                            clay_amount,
                            stone_amount,
                        } => {
                            let amount = match player.house {
                                House::Wood => *wood_amount,
                                House::Clay => *clay_amount,
                                House::Stone => *stone_amount,
                            };
                            if amount > 0 {
                                auto_gains.push((Some(*good), amount));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        // Apply collected automatic gains
        for (good, amount) in auto_gains {
            if let Some(good) = good {
                player.supply.gain(good, amount);
            }
        }

        // A062 樽詰ビール (Beer Keg): exchange n grain (1..=3) for exactly
        // 3 food and n - 1 bonus points.
        if plan.a062_grain > 0
            && owns("A062", &player.played_cards)
            && player.supply.grain >= plan.a062_grain
        {
            let n = plan.a062_grain;
            player.supply.grain -= n;
            player.supply.food = player.supply.food.checked_add(3).ok_or("food overflow")?;
            player.card_points = player
                .card_points
                .checked_add(i32::try_from(n - 1).map_err(|_| "points overflow")?)
                .ok_or("points overflow")?;
        }

        // C055 アトリエ (Studio): exactly one of wood/clay -> 2 food or
        // stone -> 3 food.
        if let Some(good) = plan.c055_convert {
            if owns("C055", &player.played_cards) && player.supply.get(good) >= 1 {
                player.supply.pay(good, 1)?;
                let food = match good {
                    Good::Wood | Good::Clay => 2,
                    Good::Stone => 3,
                    _ => unreachable!("c055_convert is validated to wood/clay/stone"),
                };
                player.supply.food = player
                    .supply
                    .food
                    .checked_add(food)
                    .ok_or("food overflow")?;
            }
        }

        // C059 シュナップス蒸留所 (Schnapps Distillery): cook 1 vegetable
        // into 5 food.
        if plan.c059_cook && owns("C059", &player.played_cards) && player.supply.vegetable >= 1 {
            player.supply.vegetable -= 1;
            player.supply.food = player.supply.food.checked_add(5).ok_or("food overflow")?;
        }

        // C063 クラフトビール醸造所 (Craft Brewery): 1 grain from supply
        // plus the field grain secured at the start of the field phase ->
        // 4 food and 2 bonus points. Indivisible exchange: both grains must
        // be available, otherwise the field grain is restored.
        if plan.c063_brew && owns("C063", &player.played_cards) {
            if let Some(cell_idx) = c063_field_cell[id] {
                if player.supply.grain >= 1 {
                    // Both grains available: consume supply grain, grant rewards
                    player.supply.grain -= 1;
                    player.supply.food =
                        player.supply.food.checked_add(4).ok_or("food overflow")?;
                    player.card_points =
                        player.card_points.checked_add(2).ok_or("points overflow")?;
                } else {
                    // Supply grain unavailable: restore field grain (indivisible exchange fails).
                    // The field phase may have cleared the crop to `None` when the secured grain
                    // was the last one on the field; restore it so the exchange is truly
                    // "both or neither".
                    if let Some(cell) = player.farm.get_mut(cell_idx) {
                        match cell.tile {
                            Tile::Field {
                                crop: Some(Crop::Grain),
                                mut remaining,
                            } => {
                                remaining += 1;
                                cell.tile = Tile::Field {
                                    crop: Some(Crop::Grain),
                                    remaining,
                                };
                            }
                            Tile::Field {
                                crop: None,
                                remaining: 0,
                            } => {
                                cell.tile = Tile::Field {
                                    crop: Some(Crop::Grain),
                                    remaining: 1,
                                };
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        // D062 ビールタップ (Beer Tap): exchange exactly 2/3/4 grain for
        // 3/6/9 food (one shared choice per harvest).
        if plan.d062_grain >= 2
            && owns("D062", &player.played_cards)
            && player.supply.grain >= plan.d062_grain
        {
            let n = plan.d062_grain;
            player.supply.grain -= n;
            let food = match n {
                2 => 3,
                3 => 6,
                4 => 9,
                _ => unreachable!("d062_grain is validated to 0/2/3/4"),
            };
            player.supply.food = player
                .supply
                .food
                .checked_add(food)
                .ok_or("food overflow")?;
        }

        // D084 飼料ペレット (Feed Pellets): convert 1 vegetable into 1
        // animal of a type already owned, placed into an existing pasture
        // or stable with room.
        if let Some(animal) = plan.d084_animal {
            if owns("D084", &player.played_cards)
                && player.supply.vegetable >= 1
                && player.animal_count(animal) > 0
                && place_one_animal(player, animal)
            {
                player.supply.vegetable -= 1;
            }
        }
    }
    Ok(())
}

/// Execute plan-driven [`CardEffect::SpendResource`] choices matching `trigger`
/// for each player. Best-effort on unaffordable/unowned choices (matches the
/// sibling `execute_harvest_feeding_exchanges` contract).
fn execute_harvest_spend_resources(
    players: &mut [Player],
    plans: &[FeedingPlan],
    card_set: &crate::cards::CardSet,
    trigger: crate::cards::SpendResourceTrigger,
) -> Result<()> {
    let card_effects: std::collections::HashMap<&str, &Vec<CardEffect>> = card_set
        .definitions
        .iter()
        .map(|c| (c.id.as_str(), &c.effects))
        .collect();

    for (player, plan) in players.iter_mut().zip(plans.iter()) {
        if plan.spend_choices.is_empty() {
            continue;
        }
        let played = player.played_cards.clone();
        for cid in &played {
            let Some(&option_idx) = plan.spend_choices.get(cid.as_str()) else {
                continue;
            };
            let Some(effects) = card_effects.get(cid.as_str()) else {
                continue;
            };
            for effect in effects.iter() {
                if let CardEffect::SpendResource {
                    trigger: effect_trigger,
                    options,
                    ..
                } = effect
                {
                    if *effect_trigger != trigger {
                        continue;
                    }
                    let Some(option) = options.get(option_idx) else {
                        continue;
                    };
                    let resolved = option.resolve(player, None);
                    if resolved.is_affordable(player) {
                        crate::card_events::apply_resolved_spend_option(
                            player, &resolved, card_set,
                        )?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Place one `animal` into the first pasture holding this species (or an
/// empty pasture) with free capacity, else into the first empty unfenced
/// stable cell. Returns false when there is no room: the calling exchange
/// then resolves to nothing (no animal is taken).
/// Return the best food-per-1-grain baking rate among the player's owned
/// baking improvements (ClayOven=5, StoneOven=4, Hearth=3, Fireplace=2).
fn best_baking_food_per_grain(player: &Player) -> Option<u32> {
    player
        .improvements
        .iter()
        .filter_map(|imp| match imp {
            Improvement::ClayOven => Some(5),
            Improvement::StoneOven => Some(4),
            Improvement::Hearth4 | Improvement::Hearth5 => Some(3),
            Improvement::Fireplace2 | Improvement::Fireplace3 => Some(2),
            _ => None,
        })
        .max()
}

/// Count empty unfenced stables on the player's farm (C049 Beer Stall).
fn empty_unfenced_stable_count(player: &Player) -> u32 {
    player
        .farm
        .iter()
        .filter(|c| c.stable && matches!(c.tile, Tile::Empty) && c.stable_animal.is_none())
        .count() as u32
}

/// Check whether `supply` holds enough of every good listed in `give`.
fn can_afford_exchange(supply: &Supply, give: &[(Good, u32)]) -> bool {
    let mut totals = [0u32; 7];
    let idx = |g: Good| match g {
        Good::Wood => 0,
        Good::Clay => 1,
        Good::Reed => 2,
        Good::Stone => 3,
        Good::Grain => 4,
        Good::Vegetable => 5,
        Good::Food => 6,
    };
    for &(g, amt) in give {
        let slot = &mut totals[idx(g)];
        let Some(sum) = slot.checked_add(amt) else {
            return false;
        };
        *slot = sum;
    }
    [
        Good::Wood,
        Good::Clay,
        Good::Reed,
        Good::Stone,
        Good::Grain,
        Good::Vegetable,
        Good::Food,
    ]
    .iter()
    .all(|&g| supply.get(g) >= totals[idx(g)])
}

/// Apply one verified execution of `option` for `owner_id`.
fn apply_harvest_exchange_option(
    players: &mut [Player],
    owner_id: usize,
    option: &HarvestExchangeOption,
) -> Result<bool> {
    let bake_food = if option.use_baking_improvement {
        match best_baking_food_per_grain(&players[owner_id]) {
            Some(rate) => rate,
            None => return Ok(false),
        }
    } else {
        0
    };
    if !can_afford_exchange(&players[owner_id].supply, &option.give) {
        return Ok(false);
    }
    for &(g, amt) in &option.give {
        players[owner_id].supply.pay(g, amt)?;
    }
    for &(g, amt) in &option.receive_goods {
        let next = players[owner_id]
            .supply
            .get(g)
            .checked_add(amt)
            .ok_or("harvest exchange resource overflow")?;
        players[owner_id].supply.set(g, next);
    }
    if bake_food > 0 {
        players[owner_id].supply.food = players[owner_id]
            .supply
            .food
            .checked_add(bake_food)
            .ok_or("harvest exchange food overflow")?;
    }
    if option.receive_bonus_points != 0 {
        players[owner_id].bonus_points = players[owner_id]
            .bonus_points
            .checked_add(option.receive_bonus_points)
            .ok_or("harvest exchange bonus points overflow")?;
    }
    if !option.others_receive_goods.is_empty() {
        for (other_id, other_player) in players.iter_mut().enumerate() {
            if other_id == owner_id {
                continue;
            }
            for &(g, amt) in &option.others_receive_goods {
                let next = other_player
                    .supply
                    .get(g)
                    .checked_add(amt)
                    .ok_or("harvest exchange other-player resource overflow")?;
                other_player.supply.set(g, next);
            }
        }
    }
    Ok(true)
}

/// Execute generic `CardEffect::HarvestExchange` cards scheduled at `phase`.
fn execute_harvest_exchanges(
    phase: HarvestExchangePhase,
    players: &mut [Player],
    plans: &[FeedingPlan],
    card_definitions: &[CardDefinition],
    vegetables_harvested: &[u32],
    exchange_uses: &mut [std::collections::HashMap<String, u32>],
) -> Result<()> {
    let card_effects: std::collections::HashMap<&str, &Vec<CardEffect>> = card_definitions
        .iter()
        .map(|c| (c.id.as_str(), &c.effects))
        .collect();

    for owner_id in 0..players.len() {
        let Some(plan) = plans.get(owner_id) else {
            continue;
        };
        // Pass 1: plan-driven optional exchanges for this phase.
        for choice in &plan.harvest_exchanges {
            if choice.times == 0 {
                continue;
            }
            if !players[owner_id]
                .played_cards
                .iter()
                .any(|c| c == &choice.card_id)
            {
                continue;
            }
            let Some(effects) = card_effects.get(choice.card_id.as_str()) else {
                continue;
            };
            let Some((cap, condition, option)) = effects.iter().find_map(|eff| {
                if let CardEffect::HarvestExchange {
                    phase: eff_phase,
                    cap,
                    condition,
                    options,
                } = eff
                {
                    if *eff_phase == phase {
                        options
                            .get(choice.option_index)
                            .map(|opt| (*cap, *condition, opt.clone()))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }) else {
                continue;
            };
            let max_uses = match cap {
                HarvestExchangeCap::OncePerHarvest => 1,
                HarvestExchangeCap::FixedMax(n) => n,
                HarvestExchangeCap::PerEmptyUnfencedStable => {
                    empty_unfenced_stable_count(&players[owner_id])
                }
            };
            let used = *exchange_uses[owner_id].get(&choice.card_id).unwrap_or(&0);
            let allowed = choice.times.min(max_uses.saturating_sub(used));
            for _ in 0..allowed {
                let cond_ok = match condition {
                    HarvestExchangeCondition::Always => true,
                    HarvestExchangeCondition::VegetablesHarvestedSupplyThreshold {
                        optional_at,
                        ..
                    } => {
                        vegetables_harvested.get(owner_id).copied().unwrap_or(0) >= 1
                            && players[owner_id].supply.vegetable >= optional_at
                    }
                };
                if !cond_ok {
                    break;
                }
                if !apply_harvest_exchange_option(players, owner_id, &option)? {
                    break;
                }
                *exchange_uses[owner_id]
                    .entry(choice.card_id.clone())
                    .or_insert(0) += 1;
            }
        }

        // Pass 2: mandatory exchanges (e.g. A059 when >= 1 vegetable was
        // harvested and supply still holds >= 4 vegetables).
        let played: Vec<String> = players[owner_id].played_cards.clone();
        for cid in played {
            if *exchange_uses[owner_id].get(&cid).unwrap_or(&0) > 0 {
                continue;
            }
            let Some(effects) = card_effects.get(cid.as_str()) else {
                continue;
            };
            for eff in effects.iter() {
                if let CardEffect::HarvestExchange {
                    phase: eff_phase,
                    condition:
                        HarvestExchangeCondition::VegetablesHarvestedSupplyThreshold {
                            mandatory_at,
                            ..
                        },
                    options,
                    ..
                } = eff
                {
                    if *eff_phase == phase
                        && vegetables_harvested.get(owner_id).copied().unwrap_or(0) >= 1
                        && players[owner_id].supply.vegetable >= *mandatory_at
                    {
                        if let Some(opt) = options.first() {
                            if apply_harvest_exchange_option(players, owner_id, opt)? {
                                *exchange_uses[owner_id].entry(cid.clone()).or_insert(0) += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn place_one_animal(player: &mut Player, animal: Animal) -> bool {
    let capacities: Vec<u32> = player
        .pastures
        .iter()
        .map(|past| player.pasture_capacity(past))
        .collect();
    for (i, past) in player.pastures.iter_mut().enumerate() {
        if past.quantity < capacities[i] && (past.animal == Some(animal) || past.animal.is_none()) {
            past.animal = Some(animal);
            past.quantity += 1;
            return true;
        }
    }
    if let Some(i) = player
        .farm
        .iter()
        .position(|c| c.stable && matches!(c.tile, Tile::Empty) && c.stable_animal.is_none())
    {
        player.farm[i].stable_animal = Some(animal);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {

    use super::*;
    #[test]
    fn newborn_costs_one_food_and_is_reset_after_harvest() {
        let mut player = Player::new(0, 3);
        player.family = 3;
        player.newborns = 1;
        feed(&mut player, &FeedingPlan::default()).unwrap();
        assert_eq!(player.begging, 2);
    }
    #[test]
    fn edible_breeding_pair_must_be_used_to_feed() {
        let mut player = Player::new(0, 0);
        player.improvements.push(Improvement::Hearth4);
        player.pet = Some(Animal::Sheep);
        player.farm[14].stable = true;
        player.farm[14].stable_animal = Some(Animal::Sheep);
        feed(&mut player, &FeedingPlan::default()).unwrap();
        assert_eq!(player.begging, 0);
        assert_eq!(player.animal_count(Animal::Sheep), 0);
    }
    #[test]
    fn priorities_can_preserve_grain_when_food_is_sufficient() {
        let mut original = Player::new(0, 2);
        original.supply.grain = 4;
        original.improvements.push(Improvement::Hearth4);
        original.pet = Some(Animal::Cattle);
        let mut eat_grain = original.clone();
        let mut eat_cattle = original.clone();
        let grain_first = FeedingPlan::default();
        let mut cattle_first = FeedingPlan::default();
        cattle_first.priorities.swap(5, 8);
        cattle_first.preserve_pairs_first = false;
        feed(&mut eat_grain, &grain_first).unwrap();
        feed(&mut eat_cattle, &cattle_first).unwrap();
        assert!(eat_cattle.supply.grain > eat_grain.supply.grain);
    }
    #[test]
    fn plan_rejects_missing_and_repeated_sources() {
        let mut plan = FeedingPlan::default();
        plan.priorities.push(FeedSource::Cattle);
        assert!(plan.validate().is_err());
        plan.priorities.pop();
        plan.priorities.pop();
        assert!(plan.validate().is_err());
    }
}

#[cfg(test)]
mod craft_option_tests {
    use super::*;

    #[test]
    fn craft_processing_is_optional_even_after_all_meals_paid() {
        let mut player = Player::new(0, 4);
        player.improvements.push(Improvement::Joinery);
        player.supply.wood = 2;
        let plan = FeedingPlan {
            extra_crafting: vec![Improvement::Joinery],
            ..FeedingPlan::default()
        };
        feed(&mut player, &plan).unwrap();
        assert_eq!(player.begging, 0);
        assert_eq!(player.supply.wood, 1);
        assert_eq!(player.supply.food, 2);

        let mut player = Player::new(0, 4);
        player.improvements.push(Improvement::Joinery);
        player.supply.wood = 2;
        feed(&mut player, &FeedingPlan::default()).unwrap();
        assert_eq!(player.supply.wood, 2);
        assert_eq!(player.supply.food, 0);
    }

    #[test]
    fn each_owned_craft_workshop_may_process_once_per_harvest() {
        let mut player = Player::new(0, 4);
        player.improvements.extend([
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ]);
        player.supply.wood = 1;
        player.supply.clay = 1;
        player.supply.reed = 1;
        let plan = FeedingPlan {
            extra_crafting: vec![
                Improvement::Joinery,
                Improvement::Pottery,
                Improvement::Basketry,
            ],
            ..FeedingPlan::default()
        };
        feed(&mut player, &plan).unwrap();
        assert_eq!(player.supply.food, 7);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.supply.reed, 0);
    }

    #[test]
    fn invalid_workshop_reuse_and_unowned_conversion_are_rejected() {
        let mut player = Player::new(0, 0);
        player.improvements.push(Improvement::Joinery);
        player.supply.wood = 2;
        let plan = FeedingPlan {
            extra_crafting: vec![Improvement::Joinery],
            ..FeedingPlan::default()
        };
        assert!(feed(&mut player, &plan).is_err());

        let mut plan = FeedingPlan {
            extra_crafting: vec![Improvement::Joinery, Improvement::Joinery],
            ..FeedingPlan::default()
        };
        assert!(plan.validate().is_err());
        plan.extra_crafting = vec![Improvement::Hearth4];
        assert!(plan.validate().is_err());

        let mut player = Player::new(0, 4);
        player.supply.wood = 1;
        let plan = FeedingPlan {
            extra_crafting: vec![Improvement::Joinery],
            ..FeedingPlan::default()
        };
        assert!(feed(&mut player, &plan).is_err());
    }

    #[test]
    fn old_feeding_plan_json_defaults_extra_crafting_to_no_processing() {
        let serialized = serde_json::to_string(&FeedingPlan::default()).unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&serialized).unwrap();
        value.as_object_mut().unwrap().remove("extra_crafting");
        let recovered: FeedingPlan = serde_json::from_value(value).unwrap();
        assert!(recovered.extra_crafting.is_empty());
    }
}

// --- Phase 3 engine tests (compose batch t_85a3bee7, special field cards) ---
#[cfg(test)]
mod special_fields_engine_tests {
    use crate::card_events::dispatch_play;
    use crate::cards::special_field_band_b_cards;
    use crate::cards::{special_field_band_d_cards, special_field_band_e_cards};
    use crate::cards::{CardRequirement, CardSet};
    use crate::engine::{apply_sow_card_field, first_legal_plow_cell, sow, Plant};
    use crate::model::*;
    use crate::registry::{build_default_registry, card_set_from_registry};
    use std::collections::{BTreeMap, BTreeSet};

    /// Games are built from the full default registry (the special-field cards
    /// are registered there); `with_cards` must be able to deal real hands.
    fn default_set() -> CardSet {
        card_set_from_registry(&build_default_registry().unwrap())
    }

    fn full_set() -> CardSet {
        let mut defs = special_field_band_b_cards();
        defs.extend(special_field_band_d_cards());
        defs.extend(special_field_band_e_cards());
        CardSet { definitions: defs }
    }

    fn play_card(players: &mut [Player], id: &str) {
        let set = full_set();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        let mut cards = crate::cards::CardState::default();
        dispatch_play(
            &set,
            0,
            id,
            0,
            &mut cards,
            players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false, // not a Major/Minor Improvement action
        )
        .unwrap_or_else(|e| panic!("play {id}: {e}"));
    }

    fn game_with_fields(fields: Vec<CardField>) -> Game {
        // 3 players: the default registry contains 3+-only cards (e.g. A133),
        // so a 2-player config cannot build a game from the full set.
        let config = Config {
            players: 4,
            ..Config::default()
        };
        let mut game = Game::with_cards(config, default_set()).unwrap();
        game.public.players[0].card_fields = fields;
        game
    }

    fn card_field(id: &str, sown: Option<SowableGood>, remaining: u8) -> CardField {
        let mut f = CardField::new("test field", id);
        // Real card fields carry the definition's allowed goods; the rotate
        // hook re-sows through CardField::sow, which enforces that list.
        f.allowed_goods = vec![
            SowableGood::Grain,
            SowableGood::Vegetable,
            SowableGood::Wood,
            SowableGood::Stone,
        ];
        f.sown = sown;
        f.remaining = remaining;
        f
    }

    // -- D075 樹木畑: sow 3×2=6 wood, wood never enters crop scoring. --
    #[test]
    fn d075_play_sows_six_wood_counts_as_field() {
        // D075 requires 職業1: B113 is an occupation and gives the +1.
        let mut players = vec![Player::new(0, 10)];
        players[0].played_cards.push("B113".into());
        players[0].supply.wood = 5;
        play_card(&mut players, "D075");
        assert_eq!(players[0].card_fields.len(), 1);
        assert_eq!(players[0].card_fields[0].source_card_id, "D075");
        assert_eq!(players[0].fields(), 1, "card field counts as +1 field");
        apply_sow_card_field(&mut players[0], 0, SowableGood::Wood).unwrap();
        assert_eq!(
            players[0].card_fields[0].remaining, 6,
            "3 initial × 2 multiplier"
        );
        assert_eq!(players[0].supply.wood, 4, "sowing pays 1 wood");
        assert_eq!(
            players[0].total_crop(Crop::Grain) + players[0].total_crop(Crop::Vegetable),
            0,
            "wood never enters crop scoring"
        );
        assert!(
            apply_sow_card_field(&mut players[0], 0, SowableGood::Grain).is_err(),
            "D075 rejects grain"
        );
    }

    // -- E080 石の庭: sow 2×3=6 stone. --
    #[test]
    fn e080_play_sows_six_stone() {
        let mut players = vec![Player::new(0, 10)];
        players[0].supply.stone = 5;
        play_card(&mut players, "E080");
        apply_sow_card_field(&mut players[0], 0, SowableGood::Stone).unwrap();
        assert_eq!(
            players[0].card_fields[0].remaining, 6,
            "2 initial × 3 multiplier"
        );
        assert_eq!(players[0].fields(), 1);
        assert_eq!(
            players[0].total_crop(Crop::Grain),
            0,
            "stone not in crop scoring"
        );
    }

    // -- E068: 3×1=3 wood; last harvest gains 1 vegetable, only when emptied. --
    #[test]
    fn e068_last_wood_harvest_gains_vegetable_only_when_emptied() {
        let mut game = game_with_fields(vec![{
            let mut f = card_field("E068", Some(SowableGood::Wood), 3);
            f.on_last_harvest = Some(CardFieldHook::GainVegetableOnLastWood);
            f
        }]);
        game.public.players[0].supply.vegetable = 0;
        game.harvest_fields().unwrap();
        assert_eq!(
            game.public.players[0].supply.vegetable, 0,
            "not the last yet"
        );
        assert_eq!(game.public.players[0].card_fields[0].remaining, 2);
        game.harvest_fields().unwrap();
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        game.harvest_fields().unwrap();
        assert_eq!(
            game.public.players[0].supply.vegetable, 1,
            "last wood grants 1 vegetable"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 3,
            "wood returns as Good::Wood"
        );
    }

    // -- E069: last vegetable plows with engine plow legality; decline on none. --
    #[test]
    fn e069_last_vegetable_plows_legally_or_declines() {
        // Case 1: a legal adjacent cell exists (grid has 1 field at cell 0).
        let mut game = game_with_fields(vec![{
            let mut f = card_field("E069", Some(SowableGood::Vegetable), 1);
            f.on_last_harvest = Some(CardFieldHook::PlowFieldOnLastVegetable);
            f
        }]);
        game.public.players[0].farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(
            first_legal_plow_cell(&game.public.players[0]).is_some(),
            "test setup must leave a legal cell"
        );
        game.harvest_fields().unwrap();
        assert_eq!(
            game.public.players[0].grid_fields(),
            2,
            "hook plowed with engine plow legality"
        );
        // Case 2: no legal cell (all empties stabled) -> decline, no error.
        let mut game = game_with_fields(vec![{
            let mut f = card_field("E069", Some(SowableGood::Vegetable), 1);
            f.on_last_harvest = Some(CardFieldHook::PlowFieldOnLastVegetable);
            f
        }]);
        game.public.players[0].farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        for cell in game.public.players[0].farm.iter_mut() {
            if matches!(cell.tile, Tile::Empty) {
                cell.stable = true;
            }
        }
        game.harvest_fields().unwrap();
        assert_eq!(
            game.public.players[0].grid_fields(),
            1,
            "no legal cell: decline is a no-op, never an error"
        );
    }

    // -- E070: rotate to the opposite crop on the last harvest. --
    #[test]
    fn e070_rotates_grain_to_vegetable_and_back() {
        let mut game = game_with_fields(vec![{
            let mut f = card_field("E070", Some(SowableGood::Grain), 1);
            f.on_last_harvest = Some(CardFieldHook::RotateCropOnLastHarvest);
            f
        }]);
        game.harvest_fields().unwrap();
        let f = &game.public.players[0].card_fields[0];
        assert_eq!(f.sown, Some(SowableGood::Vegetable));
        assert_eq!(f.remaining, 2, "rotated vegetable stack is 2");
        game.harvest_fields().unwrap();
        let f = &game.public.players[0].card_fields[0];
        assert_eq!(f.remaining, 1, "rotate sow must not re-fire the hook");
        game.harvest_fields().unwrap();
        let f = &game.public.players[0].card_fields[0];
        assert_eq!(f.sown, Some(SowableGood::Grain));
        assert_eq!(f.remaining, 3, "rotated grain stack is 3");
    }

    // -- E072: +1 food per harvest with ≥1 good; fallow grants 0. --
    #[test]
    fn e072_gains_food_only_when_harvesting() {
        let mut game = game_with_fields(vec![{
            let mut f = card_field("E072", Some(SowableGood::Vegetable), 2);
            f.on_any_harvest = Some(CardFieldHook::GainFoodOnAnyHarvest);
            f
        }]);
        let food0 = game.public.players[0].supply.food;
        game.harvest_fields().unwrap();
        assert_eq!(game.public.players[0].supply.food, food0 + 1);
        game.harvest_fields().unwrap();
        assert_eq!(game.public.players[0].supply.food, food0 + 2);
        // Fallow: remaining 0 -> no harvest -> no food.
        game.harvest_fields().unwrap();
        assert_eq!(
            game.public.players[0].supply.food,
            food0 + 2,
            "fallow field grants 0 food (max once per field per harvest)"
        );
    }

    // -- B072: sow on 1-2 space pastures, capacity drop, 3+ denied, harvest. --
    #[test]
    fn b072_pasture_sow_capacity_and_harvest() {
        let config = Config {
            players: 4,
            ..Config::default()
        };
        let mut game = Game::with_cards(config, default_set()).unwrap();
        {
            let p = &mut game.public.players[0];
            p.played_cards.push("B072".into());
            p.supply.grain = 5;
            p.supply.vegetable = 5;
            p.farm[0].tile = Tile::Pasture { id: 0 };
            p.farm[3].tile = Tile::Pasture { id: 1 };
            p.farm[4].tile = Tile::Pasture { id: 1 };
            p.farm[6].tile = Tile::Pasture { id: 2 };
            p.farm[7].tile = Tile::Pasture { id: 2 };
            p.farm[8].tile = Tile::Pasture { id: 2 };
            p.pastures = vec![
                Pasture {
                    id: 0,
                    cells: vec![0],
                    animal: Some(Animal::Sheep),
                    quantity: 2,
                },
                Pasture {
                    id: 1,
                    cells: vec![3, 4],
                    animal: None,
                    quantity: 0,
                },
                Pasture {
                    id: 2,
                    cells: vec![6, 7, 8],
                    animal: None,
                    quantity: 0,
                },
            ];
        }
        let p = &mut game.public.players[0];
        sow(
            p,
            &[Plant {
                cell: 0,
                crop: Crop::Grain,
                extra: false,
            }],
        )
        .unwrap();
        assert_eq!(p.card_fields.len(), 1);
        assert_eq!(p.card_fields[0].pasture_id, Some(0));
        assert_eq!(p.card_fields[0].remaining, 3);
        assert_eq!(p.fields(), 1, "sown pasture counts as +1 field");
        assert_eq!(
            p.pasture_capacity(&p.pastures[0]),
            1,
            "1-space: 2 - 1 after sow"
        );
        assert!(
            p.pastures[0].quantity > p.pasture_capacity(&p.pastures[0]),
            "over-capacity detected by the single capacity value"
        );
        sow(
            p,
            &[Plant {
                cell: 3,
                crop: Crop::Vegetable,
                extra: false,
            }],
        )
        .unwrap();
        assert_eq!(
            p.pasture_capacity(&p.pastures[1]),
            2,
            "2-space: 4 - 2 after sow"
        );
        assert!(
            sow(
                p,
                &[Plant {
                    cell: 6,
                    crop: Crop::Grain,
                    extra: false,
                }]
            )
            .is_err(),
            "3-space pasture is denied"
        );
        assert!(
            sow(
                p,
                &[Plant {
                    cell: 0,
                    crop: Crop::Grain,
                    extra: false,
                }]
            )
            .is_err(),
            "a pasture can carry at most one sown crop"
        );
        // Field phase decrements the sown pasture crop.
        game.harvest_fields().unwrap();
        assert_eq!(
            game.public.players[0].card_fields[0].remaining, 2,
            "-1 per harvest"
        );
        // Without B072 played, sowing onto a pasture is rejected.
        let p1 = &mut game.public.players[1];
        assert!(sow(
            p1,
            &[Plant {
                cell: 0,
                crop: Crop::Grain,
                extra: false,
            }]
        )
        .is_err());
    }

    // -- B113/B141: playing creates the card field (+1 field); B141 is 3+. --
    #[test]
    fn b113_b141_play_counts_as_field() {
        let mut players = vec![Player::new(0, 10), Player::new(1, 10), Player::new(2, 10)];
        play_card(&mut players, "B113");
        assert_eq!(players[0].card_fields.len(), 1);
        assert_eq!(players[0].card_fields[0].source_card_id, "B113");
        assert_eq!(players[0].fields(), 1);
        let mut players = vec![Player::new(0, 10), Player::new(1, 10), Player::new(2, 10)];
        play_card(&mut players, "B141");
        assert_eq!(players[0].fields(), 1);
        let b141 = full_set().definition("B141").unwrap().clone();
        assert!(
            b141.effects.iter().any(|e| matches!(
                e,
                crate::cards::CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                }
            )),
            "B141 must require 3+ players (base ledger eligible_2=no)"
        );
    }

    // -- D025: counts as field via card field; no housing passive remains. --
    #[test]
    fn d025_play_creates_field_and_counts_occupation() {
        let mut players = vec![Player::new(0, 10)];
        play_card(&mut players, "D025");
        assert_eq!(players[0].card_fields.len(), 1);
        assert_eq!(players[0].fields(), 1);
        // dispatch_play only runs the effects; the play action itself moves
        // the card into played area, mirrored here for the count check.
        players[0].played_cards.push("D025".into());
        // D025 counts +1 occupation although it is played as a minor.
        assert_eq!(crate::cards::occupation_count(&full_set(), &players[0]), 1);
        let d025 = full_set().definition("D025").unwrap().clone();
        assert!(
            !d025
                .effects
                .iter()
                .any(|e| matches!(e, crate::cards::CardEffect::Passive { .. })),
            "D025 grants no housing (placeholder removed)"
        );
    }

    // -- Save/load: hooks are rebuilt from card definitions. --
    #[test]
    fn load_json_rebuilds_card_field_hooks() {
        let config = Config {
            players: 4,
            ..Config::default()
        };
        let mut game = Game::with_cards(config, default_set()).unwrap();
        // Hooks are #[serde(skip)]: after a save/deserialization cycle they
        // come back as None. load_json runs rebuild_card_field_hooks before
        // hashing/validation; exercise that rebuild directly.
        let mut f = card_field("E068", Some(SowableGood::Wood), 3);
        f.on_last_harvest = None;
        f.on_any_harvest = None;
        game.public.players[0].card_fields = vec![f];
        game.rebuild_card_field_hooks();
        let f = &game.public.players[0].card_fields[0];
        assert_eq!(
            f.on_last_harvest,
            Some(CardFieldHook::GainVegetableOnLastWood),
            "rebuild must restore hooks from the E068 definition"
        );
    }
}

#[cfg(test)]
mod harvest_feeding_tests {
    use super::*;
    use crate::cards::{
        CardDefinition, CardEffect, CardKind, FeedingExchangeOption, PostPlayDestination,
    };
    use crate::model::{Animal, Cell, Crop, Good, Pasture, Player, Tile};

    fn make_player_with_cards(cards: &[&str]) -> Player {
        let mut player = Player::new(0, 0);
        for c in cards {
            player.played_cards.push(c.to_string());
        }
        player
    }

    fn card_defs() -> Vec<CardDefinition> {
        vec![
            CardDefinition {
                use_limit: None,
                id: "A062".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 1)],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 1)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 2)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 1,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 3)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 2,
                            receive_animal: false,
                        },
                    ],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "C055".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Clay, 1), (Good::Reed, 1)],
                points: 1,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![
                        FeedingExchangeOption {
                            give: vec![(Good::Wood, 1)],
                            take_field_grain: false,
                            receive_food: 2,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Clay, 1)],
                            take_field_grain: false,
                            receive_food: 2,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Stone, 1)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 0,
                            receive_animal: false,
                        },
                    ],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "C059".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Stone, 2), (Good::Vegetable, 1)],
                points: 2,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Vegetable, 1)],
                        take_field_grain: false,
                        receive_food: 5,
                        receive_points: 0,
                        receive_animal: false,
                    }],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "C063".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 2), (Good::Clay, 1)],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Grain, 1)],
                        take_field_grain: true,
                        receive_food: 4,
                        receive_points: 2,
                        receive_animal: false,
                    }],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "D012".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingGain {
                    good: Some(Good::Food),
                    amount: 1,
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "D062".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Grain, 1)],
                points: 1,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 2)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 3)],
                            take_field_grain: false,
                            receive_food: 6,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 4)],
                            take_field_grain: false,
                            receive_food: 9,
                            receive_points: 0,
                            receive_animal: false,
                        },
                    ],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "D084".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Vegetable, 1)],
                        take_field_grain: false,
                        receive_food: 0,
                        receive_points: 0,
                        receive_animal: true,
                    }],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
        ]
    }

    #[test]
    fn a062_exchanges_grain_for_food_and_points() {
        let mut player = make_player_with_cards(&["A062"]);
        player.supply.grain = 3;
        let plan = FeedingPlan {
            a062_grain: 3,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 3);
        assert_eq!(p.card_points, 2);
    }

    #[test]
    fn a062_declines_when_zero() {
        let mut player = make_player_with_cards(&["A062"]);
        player.supply.grain = 3;
        let plan = FeedingPlan {
            a062_grain: 0,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 3);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn a062_fails_when_not_enough_grain() {
        let mut player = make_player_with_cards(&["A062"]);
        player.supply.grain = 1;
        let plan = FeedingPlan {
            a062_grain: 3,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn a062_fails_when_not_owned() {
        let mut player = make_player_with_cards(&[]);
        player.supply.grain = 3;
        let plan = FeedingPlan {
            a062_grain: 2,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 3);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn c055_converts_wood_clay_stone_to_food() {
        for (give, expected_food) in [(Good::Wood, 2), (Good::Clay, 2), (Good::Stone, 3)] {
            let mut player = make_player_with_cards(&["C055"]);
            player.supply.set(give, 1);
            let plan = FeedingPlan {
                c055_convert: Some(give),
                ..Default::default()
            };
            let mut players = [player];
            execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs())
                .unwrap();
            let p = &mut players[0];
            assert_eq!(p.supply.get(give), 0);
            assert_eq!(p.supply.food, expected_food);
        }
    }

    #[test]
    fn c055_fails_when_not_enough_resource() {
        let mut player = make_player_with_cards(&["C055"]);
        player.supply.wood = 0;
        let plan = FeedingPlan {
            c055_convert: Some(Good::Wood),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn c059_cooks_vegetable_to_food() {
        let mut player = make_player_with_cards(&["C059"]);
        player.supply.vegetable = 1;
        let plan = FeedingPlan {
            c059_cook: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.supply.food, 5);
    }

    #[test]
    fn c059_fails_when_no_vegetable() {
        let mut player = make_player_with_cards(&["C059"]);
        player.supply.vegetable = 0;
        let plan = FeedingPlan {
            c059_cook: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn c063_indivisible_exchange_succeeds_with_both_grains() {
        let mut player = make_player_with_cards(&["C063"]);
        player.supply.grain = 1;
        player.farm[0] = Cell {
            tile: Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            },
            stable: false,
            stable_animal: None,
            field_stones: 0,
            stable_extra: 0,
            clay_tokens: 0,
            wood_on_room: 0,
        };
        let c063_field_cell = [Some(0)];
        let plan = FeedingPlan {
            c063_brew: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &c063_field_cell, &card_defs())
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 4);
        assert_eq!(p.card_points, 2);
    }

    #[test]
    fn c063_indivisible_exchange_restores_field_grain_when_supply_missing() {
        let mut player = make_player_with_cards(&["C063"]);
        player.supply.grain = 0;
        player.farm[0] = Cell {
            tile: Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            },
            stable: false,
            stable_animal: None,
            field_stones: 0,
            stable_extra: 0,
            clay_tokens: 0,
            wood_on_room: 0,
        };
        let c063_field_cell = [Some(0)];
        let plan = FeedingPlan {
            c063_brew: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &c063_field_cell, &card_defs())
            .unwrap();
        let p = &mut players[0];
        // Supply grain missing -> field grain restored, no food/points
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.card_points, 0);
        assert_eq!(
            p.farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
    }

    #[test]
    fn c063_indivisible_exchange_restores_emptied_field_grain_when_supply_missing() {
        // The field phase took the last grain from the field, clearing its crop to None.
        // When supply grain is missing at feeding, the indivisible exchange fails and the
        // field grain must be restored (crop back to Some(Grain), remaining 1).
        let mut player = make_player_with_cards(&["C063"]);
        player.supply.grain = 0;
        player.farm[0] = Cell {
            tile: Tile::Field {
                crop: None,
                remaining: 0,
            },
            stable: false,
            stable_animal: None,
            field_stones: 0,
            stable_extra: 0,
            clay_tokens: 0,
            wood_on_room: 0,
        };
        let c063_field_cell = [Some(0)];
        let plan = FeedingPlan {
            c063_brew: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &c063_field_cell, &card_defs())
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.card_points, 0);
        assert_eq!(
            p.farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            }
        );
    }

    #[test]
    fn d012_automatic_food_gain() {
        let player = make_player_with_cards(&["D012"]);
        let plan = FeedingPlan::default();
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.food, 1);
    }

    #[test]
    fn d062_exchanges_grain_for_food() {
        let mut player = make_player_with_cards(&["D062"]);
        player.supply.grain = 4;
        let plan = FeedingPlan {
            d062_grain: 4,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 9);
    }

    #[test]
    fn d062_fails_when_not_enough_grain() {
        let mut player = make_player_with_cards(&["D062"]);
        player.supply.grain = 2;
        let plan = FeedingPlan {
            d062_grain: 3,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 2);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn d084_converts_vegetable_to_owned_animal() {
        let mut player = make_player_with_cards(&["D084"]);
        player.supply.vegetable = 1;
        // Add a farm cell and pasture with capacity for 2 animals
        player.farm.push(Cell::default());
        let cell_idx = player.farm.len() - 1;
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![cell_idx],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        let plan = FeedingPlan {
            d084_animal: Some(Animal::Sheep),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.pastures[0].quantity, 2);
    }

    #[test]
    fn d084_fails_when_animal_type_not_owned() {
        let mut player = make_player_with_cards(&["D084"]);
        player.supply.vegetable = 1;
        player.farm.push(Cell::default());
        let cell_idx = player.farm.len() - 1;
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![cell_idx],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        // Request cow but only own sheep
        let plan = FeedingPlan {
            d084_animal: Some(Animal::Cattle),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 1); // not consumed
        assert_eq!(p.pastures[0].quantity, 1);
    }

    #[test]
    fn d084_fails_when_no_pasture_room() {
        let mut player = make_player_with_cards(&["D084"]);
        player.supply.vegetable = 1;
        player.farm.push(Cell::default());
        let cell_idx = player.farm.len() - 1;
        // Capacity is 2 for 1 cell, so quantity=2 is at capacity
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![cell_idx],
            animal: Some(Animal::Sheep),
            quantity: 2,
        }); // at capacity
        let plan = FeedingPlan {
            d084_animal: Some(Animal::Sheep),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs()).unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 1); // not consumed
    }
}
