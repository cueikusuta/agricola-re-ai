//! Harvest operations, with external decisions specified in a replayable plan.
//! Official order: field phase, feeding phase, breeding phase.
use crate::breeding::BreedingPlan;
use crate::engine::Result;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
}
impl Default for FeedingPlan {
    fn default() -> Self {
        Self {
            priorities: FeedSource::ALL.to_vec(),
            preserve_pairs_first: true,
            extra_crafting: vec![],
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
        Ok(())
    }
}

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
    pub(crate) fn harvest_fields(&mut self) -> Result<()> {
        // Cardless games have no harvest effects at all, so skip the dispatch
        // entirely: this is the hot path for the cardless baseline.
        let carded = self.card_set.enabled();
        // The field phase is one effect chain across all players, so the budget
        // is reset once here rather than per player.
        if carded {
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        }
        for p in 0..self.public.players.len() {
            // Route the harvest trigger through the dispatcher so the event
            // budget and per-card use limits apply.
            if carded {
                crate::card_events::dispatch_harvest_field(
                    &self.card_set,
                    p,
                    &mut self.cards,
                    &mut self.public.players,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    self.public.round,
                    &self.public.used,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                    &mut self.pending,
                )?;
            }
            let p = &mut self.public.players[p];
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
        self.harvest_fields()?;
        self.feed_after_fields(feeding)?;
        for (player, plan) in self.public.players.iter_mut().zip(breeding) {
            plan.apply(player)?;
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
                    crop: Crop::Grain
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
                    crop: Crop::Grain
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
                crop: Crop::Grain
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
